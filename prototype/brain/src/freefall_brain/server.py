"""WebSocket server for the phone. One connection is one task and owns one Claude session.

Phone -> brain: {"token": "...", "model": "..."} once, then {"message": "..."} per step.
Brain -> phone: {"line": "tap 3"} for every finished action line, then {"end": true}. Failures: {"error": "..."}.
"""

import argparse
import asyncio
import hmac
import json
import logging
import os
import time
from collections.abc import AsyncIterator

from pydantic import BaseModel, ValidationError
from websockets.asyncio.server import ServerConnection, serve
from websockets.exceptions import ConnectionClosed

from freefall_brain.claude import ClaudeError, ClaudeSession, Model

logger = logging.getLogger("freefall")

MODELS: tuple[Model, ...] = ("claude-haiku-5-5", "claude-sonnet-5-6")


class Hello(BaseModel):
    token: str
    model: Model


class Step(BaseModel):
    message: str


class WarmPool:
    """Keeps one started session per model, so a new task does not wait for a process to start."""

    def __init__(self) -> None:
        self._ready: dict[Model, asyncio.Task[ClaudeSession]] = {}

    def prepare(self, model: Model) -> None:
        self._ready[model] = asyncio.create_task(ClaudeSession.start(model))

    async def take(self, model: Model) -> ClaudeSession:
        waiting = self._ready[model]
        self.prepare(model)  # first, so that a start that failed is not handed out again
        return await waiting

    async def close(self) -> None:
        for task in self._ready.values():
            await (await task).close()


async def finished_lines(pieces: AsyncIterator[str]) -> AsyncIterator[str]:
    """Turns streamed text into whole lines, each as soon as its line break arrives."""
    pending = ""
    async for piece in pieces:
        pending += piece
        *complete, pending = pending.split("\n")
        for line in complete:
            if line.strip():
                yield line.strip()
    if pending.strip():
        yield pending.strip()


async def _serve_task(connection: ServerConnection, session: ClaudeSession) -> None:
    async for raw in connection:
        step = Step.model_validate_json(raw)
        started = time.perf_counter()
        lines = 0
        async for line in finished_lines(session.ask(step.message)):
            await connection.send(json.dumps({"line": line}, ensure_ascii=False))
            lines += 1
        await connection.send(json.dumps({"end": True}))
        elapsed_ms = round((time.perf_counter() - started) * 1000)
        logger.info("step", extra={"ms": elapsed_ms, "lines": lines, **session.last_usage.model_dump()})


async def _handle(connection: ServerConnection, pool: WarmPool, token: str) -> None:
    try:
        hello = Hello.model_validate_json(await connection.recv())
    except ValidationError as error:
        await connection.close(code=1008, reason="bad hello")
        logger.warning("rejected a connection", extra={"cause": error.error_count()})
        return
    if not hmac.compare_digest(hello.token, token):
        await connection.close(code=1008, reason="wrong token")
        logger.warning("rejected a connection", extra={"cause": "wrong token"})
        return
    session = await pool.take(hello.model)
    try:
        await _serve_task(connection, session)
    except ClaudeError as error:
        logger.exception("the model failed")
        await connection.send(json.dumps({"error": str(error)}, ensure_ascii=False))
    except ConnectionClosed:
        logger.info("the phone hung up")
    finally:
        await session.close()


async def _run(host: str, port: int, token: str) -> None:
    pool = WarmPool()
    for model in MODELS:
        pool.prepare(model)
    try:
        async with serve(lambda connection: _handle(connection, pool, token), host, port) as server:
            logger.info("listening", extra={"host": host, "port": port})
            await server.serve_forever()
    finally:
        await pool.close()


class _FieldFormatter(logging.Formatter):
    """Prints the structured fields of a record as JSON after the message."""

    _standard = frozenset(logging.LogRecord("", 0, "", 0, "", None, None).__dict__) | {"message", "asctime"}

    def format(self, record: logging.LogRecord) -> str:
        fields = {name: value for name, value in record.__dict__.items() if name not in self._standard}
        return f"{super().format(record)} {json.dumps(fields, default=str)}" if fields else super().format(record)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", default="127.0.0.1", help="use this Mac's Tailscale address for a real iPhone")
    parser.add_argument("--port", type=int, default=47811)
    arguments = parser.parse_args()
    token = os.environ.get("FREEFALL_TOKEN", "")
    if len(token) < 16:
        raise SystemExit("Set FREEFALL_TOKEN to a secret of at least 16 characters; the phone sends the same one.")
    handler = logging.StreamHandler()
    handler.setFormatter(_FieldFormatter("%(asctime)s %(name)s %(message)s"))
    logging.basicConfig(level=logging.INFO, handlers=[handler])
    logging.getLogger("websockets").setLevel(logging.WARNING)
    try:
        asyncio.run(_run(arguments.host, arguments.port, token))
    except KeyboardInterrupt:
        logger.info("stopped")


if __name__ == "__main__":
    main()
