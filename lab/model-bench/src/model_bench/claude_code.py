"""Claude through the owner's own Claude Code sign-in: one warm headless process, many small requests."""

import json
import os
import subprocess
import tempfile
import time
from types import TracebackType
from typing import IO, Literal, Self

from pydantic import BaseModel, ConfigDict

from model_bench.domain import SYSTEM_PROMPT, Completion
from model_bench.providers import ProviderError

Effort = Literal["low", "medium"]


class _Loose(BaseModel):
    model_config = ConfigDict(extra="ignore")


class _Delta(_Loose):
    type: str = ""
    text: str = ""


class _StreamEvent(_Loose):
    type: str = ""
    delta: _Delta = _Delta()


class _Usage(_Loose):
    input_tokens: int = 0
    cache_read_input_tokens: int = 0
    cache_creation_input_tokens: int = 0
    output_tokens: int = 0


class _Line(_Loose):
    type: str
    event: _StreamEvent = _StreamEvent()
    result: str = ""
    is_error: bool = False
    usage: _Usage = _Usage()


def _command(model: str, effort: Effort) -> list[str]:
    return [
        "claude", "-p", "--verbose",
        "--input-format", "stream-json", "--output-format", "stream-json", "--include-partial-messages",
        "--model", model, "--effort", effort,
        "--system-prompt", SYSTEM_PROMPT,
        "--tools", "", "--strict-mcp-config", "--no-session-persistence",
    ]  # fmt: skip


def _own_environment() -> dict[str, str]:
    """A separate program on this Mac, not a child of the session that runs the benchmark."""
    keep = ("HOME", "PATH", "USER", "LOGNAME", "SHELL", "LANG", "TMPDIR")
    return {name: os.environ[name] for name in keep if name in os.environ} | {
        "CLAUDE_CODE_DISABLE_CLAUDE_MDS": "1",
        "CLAUDE_CODE_DISABLE_AUTO_MEMORY": "1",
        "ENABLE_CLAUDEAI_MCP_SERVERS": "false",
    }


class ClaudeCodeProvider:
    """Keeps one process alive. Earlier questions stay in its context, as earlier steps of a task would."""

    def __init__(self, model: str, effort: Effort) -> None:
        self._model = model
        self._effort: Effort = effort
        self._folder = tempfile.TemporaryDirectory(prefix="model-bench-")
        self._process = subprocess.Popen(
            _command(model, effort),
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            cwd=self._folder.name,
            env=_own_environment(),
        )

    def __enter__(self) -> Self:
        return self

    def __exit__(self, kind: type[BaseException] | None, error: BaseException | None, trace: TracebackType | None) -> None:
        self._process.terminate()
        self._process.wait(timeout=10)
        self._folder.cleanup()

    @property
    def name(self) -> str:
        return f"claude-code/{self._model}/{self._effort}"

    def _pipes(self) -> tuple[IO[str], IO[str]]:
        if self._process.stdin is None or self._process.stdout is None:
            raise ProviderError("claude was started without pipes")
        return self._process.stdin, self._process.stdout

    def complete(self, prompt: str) -> Completion:
        to_claude, from_claude = self._pipes()
        message = {"type": "user", "message": {"role": "user", "content": prompt}}
        started = time.perf_counter()
        to_claude.write(json.dumps(message) + "\n")
        to_claude.flush()
        first_token_ms = 0.0
        for raw in from_claude:
            line = _Line.model_validate_json(raw)
            if line.type == "stream_event" and line.event.delta.type == "text_delta" and first_token_ms == 0:
                first_token_ms = (time.perf_counter() - started) * 1000
            if line.type != "result":
                continue
            if line.is_error:
                raise ProviderError(f"{self.name} failed: {line.result[:400]}")
            usage = line.usage
            return Completion(
                text=line.result,
                first_token_ms=first_token_ms,
                total_ms=(time.perf_counter() - started) * 1000,
                prompt_tokens=usage.input_tokens + usage.cache_read_input_tokens + usage.cache_creation_input_tokens,
                output_tokens=usage.output_tokens,
            )
        detail = self._process.stderr.read()[:400] if self._process.stderr else ""
        raise ProviderError(f"{self.name} closed its output before answering: {detail}")
