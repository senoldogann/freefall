"""Thin adapters that stream one completion and time it."""

import json
import logging
import time
from collections.abc import Iterator
from typing import Protocol

import httpx
from pydantic import BaseModel, ConfigDict, ValidationError

from model_bench.domain import SYSTEM_PROMPT, SYSTEM_PROMPT_JSON, Completion, JsonAction, as_line

logger = logging.getLogger(__name__)

MAX_ATTEMPTS = 3
MAX_OUTPUT_TOKENS = 40


class ProviderError(RuntimeError):
    """The provider refused or broke the request."""


class Provider(Protocol):
    @property
    def name(self) -> str: ...

    def complete(self, prompt: str) -> Completion: ...


class _OllamaMessage(BaseModel):
    content: str = ""


class _OllamaChunk(BaseModel):
    message: _OllamaMessage = _OllamaMessage()
    done: bool = False
    prompt_eval_count: int = 0
    eval_count: int = 0


class _Delta(BaseModel):
    content: str | None = None


class _Choice(BaseModel):
    delta: _Delta = _Delta()


class _Usage(BaseModel):
    prompt_tokens: int = 0
    completion_tokens: int = 0


class _OpenAIChunk(BaseModel):
    model_config = ConfigDict(extra="ignore")

    choices: list[_Choice] = []
    usage: _Usage | None = None


def _stream_lines(client: httpx.Client, url: str, headers: dict[str, str], body: dict[str, object]) -> Iterator[str]:
    with client.stream("POST", url, headers=headers, json=body) as response:
        if not response.is_success:
            detail = response.read().decode(errors="replace")[:400]
            raise ProviderError(f"{url} answered {response.status_code} for model {body.get('model')}: {detail}")
        yield from response.iter_lines()


def _ollama_chat(client: httpx.Client, model: str, system: str, prompt: str, extra: dict[str, object]) -> Completion:
    """One local completion. Thinking is off: a phone step cannot wait for it."""
    body: dict[str, object] = {
        "model": model,
        "messages": [{"role": "system", "content": system}, {"role": "user", "content": prompt}],
        "stream": True,
        "think": False,
        "keep_alive": "1m",
        "options": {"temperature": 0, "num_ctx": 2048, "num_predict": MAX_OUTPUT_TOKENS},
        **extra,
    }
    started = time.perf_counter()
    first_token_ms = 0.0
    parts: list[str] = []
    last = _OllamaChunk()
    for line in _stream_lines(client, "http://127.0.0.1:11434/api/chat", {}, body):
        if not line:
            continue
        last = _OllamaChunk.model_validate_json(line)
        if last.message.content and not parts:
            first_token_ms = (time.perf_counter() - started) * 1000
        parts.append(last.message.content)
    return Completion(
        text="".join(parts),
        first_token_ms=first_token_ms,
        total_ms=(time.perf_counter() - started) * 1000,
        prompt_tokens=last.prompt_eval_count,
        output_tokens=last.eval_count,
    )


class OllamaProvider:
    """A local model that writes free-form action lines."""

    def __init__(self, model: str, client: httpx.Client) -> None:
        self._model = model
        self._client = client

    @property
    def name(self) -> str:
        return f"local/{self._model}"

    def complete(self, prompt: str) -> Completion:
        return _ollama_chat(self._client, self._model, SYSTEM_PROMPT, prompt, {})


class OllamaSchemaProvider:
    """A local model whose output is constrained to `JsonAction` while decoding."""

    def __init__(self, model: str, client: httpx.Client) -> None:
        self._model = model
        self._client = client

    @property
    def name(self) -> str:
        return f"schema/{self._model}"

    def complete(self, prompt: str) -> Completion:
        extra: dict[str, object] = {"format": JsonAction.model_json_schema()}
        completion = _ollama_chat(self._client, self._model, SYSTEM_PROMPT_JSON, prompt, extra)
        try:
            line = as_line(JsonAction.model_validate_json(completion.text))
        except ValidationError:
            return completion  # cut off by the token limit; scored as an invalid reply
        return completion.model_copy(update={"text": line})


class OpenAICompatibleProvider:
    """Any cloud endpoint that speaks the OpenAI chat protocol (Groq, Gemini, Cloudflare)."""

    def __init__(
        self, label: str, base_url: str, model: str, api_key: str, extra: dict[str, object], client: httpx.Client
    ) -> None:
        self._label = label
        self._url = f"{base_url}/chat/completions"
        self._model = model
        self._headers = {"Authorization": f"Bearer {api_key}"}
        self._extra = extra
        self._client = client

    @property
    def name(self) -> str:
        return f"{self._label}/{self._model}"

    def complete(self, prompt: str) -> Completion:
        body: dict[str, object] = {
            "model": self._model,
            "messages": [{"role": "system", "content": SYSTEM_PROMPT}, {"role": "user", "content": prompt}],
            "stream": True,
            "stream_options": {"include_usage": True},
            "temperature": 0,
            **self._extra,
        }
        for attempt in range(1, MAX_ATTEMPTS + 1):
            try:
                return self._complete_once(body)
            except (ProviderError, httpx.TransportError) as error:
                logger.warning(
                    "provider attempt failed", extra={"provider": self.name, "attempt": attempt, "error": str(error)}
                )
                if attempt == MAX_ATTEMPTS:
                    raise
                time.sleep(2**attempt)
        raise AssertionError("unreachable: the loop returns or raises")

    def _complete_once(self, body: dict[str, object]) -> Completion:
        started = time.perf_counter()
        first_token_ms = 0.0
        parts: list[str] = []
        usage = _Usage()
        for line in _stream_lines(self._client, self._url, self._headers, body):
            data = line.removeprefix("data:").strip()
            if not line.startswith("data:") or data == "[DONE]":
                continue
            chunk = _OpenAIChunk.model_validate(json.loads(data))
            usage = chunk.usage or usage
            text = chunk.choices[0].delta.content if chunk.choices else None
            if text and not parts:
                first_token_ms = (time.perf_counter() - started) * 1000
            parts.append(text or "")
        return Completion(
            text="".join(parts),
            first_token_ms=first_token_ms,
            total_ms=(time.perf_counter() - started) * 1000,
            prompt_tokens=usage.prompt_tokens,
            output_tokens=usage.completion_tokens,
        )
