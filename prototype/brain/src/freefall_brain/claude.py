"""One warm headless Claude Code process. It uses the owner's own sign-in and has no tools."""

import asyncio
import json
import os
import tempfile
from collections.abc import AsyncIterator
from typing import Literal

from pydantic import BaseModel, ConfigDict

from freefall_brain.prompt import SYSTEM_PROMPT

Model = Literal["claude-haiku-5-5", "claude-sonnet-5-6"]

STREAM_LIMIT_BYTES = 4 * 1024 * 1024


class ClaudeError(RuntimeError):
    """The Claude process refused, failed or stopped."""


class _Loose(BaseModel):
    model_config = ConfigDict(extra="ignore")


class _Delta(_Loose):
    type: str = ""
    text: str = ""


class _Event(_Loose):
    delta: _Delta = _Delta()


class Usage(_Loose):
    """Tokens of one answer, as Claude Code reports them."""

    input_tokens: int = 0
    cache_read_input_tokens: int = 0
    cache_creation_input_tokens: int = 0
    output_tokens: int = 0


class _Line(_Loose):
    type: str
    event: _Event = _Event()
    result: str = ""
    is_error: bool = False
    usage: Usage = Usage()


def _command(model: Model) -> list[str]:
    return [
        "claude", "-p", "--verbose",
        "--input-format", "stream-json", "--output-format", "stream-json", "--include-partial-messages",
        "--model", model, "--effort", "low",
        "--system-prompt", SYSTEM_PROMPT,
        # No tools and no MCP servers: whatever a screen says, this process can only answer with text.
        # The owner's settings stay loaded, and with them their hooks.
        "--tools", "", "--strict-mcp-config", "--no-session-persistence",
    ]  # fmt: skip


def _environment() -> dict[str, str]:
    """Only what the CLI needs. An API key in the shell would silently switch billing away from the subscription."""
    keep = ("HOME", "PATH", "USER", "LOGNAME", "SHELL", "LANG", "TMPDIR")
    return {name: os.environ[name] for name in keep if name in os.environ} | {
        "CLAUDE_CODE_DISABLE_CLAUDE_MDS": "1",
        "CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1",
        "ENABLE_CLAUDEAI_MCP_SERVERS": "false",
        # Screen text is foreign text. Without this, "@/some/path" on a screen would pull that file off this Mac.
        "CLAUDE_CODE_DISABLE_ATTACHMENTS": "1",
    }


class ClaudeSession:
    """The conversation of one task: each `ask` adds the newest screen and streams the reply."""

    def __init__(self, process: asyncio.subprocess.Process, folder: tempfile.TemporaryDirectory[str]) -> None:
        self._process = process
        self._folder = folder
        self.last_usage = Usage()

    @classmethod
    async def start(cls, model: Model) -> "ClaudeSession":
        folder = tempfile.TemporaryDirectory(prefix="freefall-")
        process = await asyncio.create_subprocess_exec(
            *_command(model),
            stdin=asyncio.subprocess.PIPE,
            stdout=asyncio.subprocess.PIPE,
            stderr=asyncio.subprocess.PIPE,
            cwd=folder.name,
            env=_environment(),
            limit=STREAM_LIMIT_BYTES,
        )
        return cls(process, folder)

    async def ask(self, message: str) -> AsyncIterator[str]:
        """Yields text pieces as Claude writes them, then returns."""
        stdin, stdout = self._process.stdin, self._process.stdout
        if stdin is None or stdout is None:
            raise ClaudeError("claude was started without pipes")
        payload = {"type": "user", "message": {"role": "user", "content": message}}
        stdin.write(json.dumps(payload).encode() + b"\n")
        await stdin.drain()
        while raw := await stdout.readline():
            line = _Line.model_validate_json(raw)
            if line.type == "stream_event" and line.event.delta.type == "text_delta":
                yield line.event.delta.text
            if line.type == "result":
                if line.is_error:
                    raise ClaudeError(f"claude reported an error: {line.result[:400]}")
                self.last_usage = line.usage
                return
        detail = (await self._process.stderr.read())[:400] if self._process.stderr else b""
        raise ClaudeError(f"claude stopped before answering: {detail.decode(errors='replace')}")

    async def close(self) -> None:
        if self._process.returncode is None:
            self._process.terminate()
            await self._process.wait()
        self._folder.cleanup()
