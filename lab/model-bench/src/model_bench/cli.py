"""Runs the decision benchmark: `model-bench --providers local/qwen3.5:2b-q4_K_M --repeat 1`."""

import argparse
import json
import logging
import os
import statistics
import sys
import time
from collections.abc import Callable, Sequence
from pathlib import Path

import httpx
from pydantic import TypeAdapter

from model_bench.claude_code import ClaudeCodeProvider
from model_bench.domain import Case, Outcome, Screen, score, unreachable_targets, user_prompt
from model_bench.providers import OllamaProvider, OllamaSchemaProvider, OpenAICompatibleProvider, Provider

DATA = Path(__file__).resolve().parents[2] / "data"

GROQ = "https://api.groq.com/openai/v1"
GEMINI = "https://generativelanguage.googleapis.com/v1beta/openai"


def _secret(name: str) -> str:
    value = os.environ.get(name, "")
    if not value:
        raise SystemExit(f"{name} is not set; it is needed for this provider")
    return value


def _build_provider(spec: str, client: httpx.Client) -> Provider:
    source, _, model = spec.partition("/")
    builders: dict[str, Callable[[], Provider]] = {
        "local": lambda: OllamaProvider(model, client),
        "schema": lambda: OllamaSchemaProvider(model, client),
        "claude": lambda: ClaudeCodeProvider(model, "low"),
        "groq": lambda: OpenAICompatibleProvider(
            "groq", GROQ, model, _secret("GROQ_API_KEY"), {"max_completion_tokens": 400, "reasoning_effort": "low"}, client
        ),
        "gemini": lambda: OpenAICompatibleProvider(
            "gemini", GEMINI, model, _secret("GEMINI_API_KEY"), {"max_tokens": 200, "reasoning_effort": "minimal"}, client
        ),
    }
    if source not in builders:
        raise SystemExit(f"unknown provider '{source}' in '{spec}'; use one of {', '.join(sorted(builders))}")
    return builders[source]()


def load_screens() -> dict[tuple[str, str], Screen]:
    screens = TypeAdapter(list[Screen]).validate_json((DATA / "screens.json").read_bytes())
    return {(screen.name, screen.language): screen for screen in screens}


def load_cases() -> list[Case]:
    return TypeAdapter(list[Case]).validate_json((DATA / "cases.json").read_bytes())


def _summary(outcomes: Sequence[Outcome]) -> str:
    first = [outcome.completion.first_token_ms for outcome in outcomes if outcome.completion.first_token_ms > 0]
    total = [outcome.completion.total_ms for outcome in outcomes]
    correct = sum(outcome.correct for outcome in outcomes)
    valid = sum(outcome.valid for outcome in outcomes)
    prompt = statistics.median(outcome.completion.prompt_tokens for outcome in outcomes)
    output = statistics.median(outcome.completion.output_tokens for outcome in outcomes)
    return (
        f"{outcomes[0].model:38} correct {correct:3}/{len(outcomes)} ({correct / len(outcomes):4.0%})  valid {valid:3}  "
        f"first token {statistics.median(first or [0]):6.0f} ms  total {statistics.median(total):6.0f} ms  "
        f"prompt {prompt:.0f} tok  output {output:.0f} tok"
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--providers", nargs="+", required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--show-errors", action="store_true")
    parser.add_argument("--interval-seconds", type=float, required=True, help="pause that keeps a free plan under its limit")
    arguments = parser.parse_args()
    logging.basicConfig(level=logging.WARNING, stream=sys.stderr)

    screens, cases = load_screens(), load_cases()
    for case in cases:
        broken = unreachable_targets(case, screens[case.screen, case.language])
        if len(broken) == len(case.accept):
            raise SystemExit(f"case {case.id}: no accepted target exists on {case.screen}/{case.language}: {broken}")

    results: list[Outcome] = []
    with httpx.Client(timeout=60, http2=False) as client:
        for spec in arguments.providers:
            provider = _build_provider(spec, client)
            warm_up = cases[0]
            provider.complete(user_prompt(warm_up, screens[warm_up.screen, warm_up.language]))
            outcomes: list[Outcome] = []
            for case in cases:
                time.sleep(arguments.interval_seconds)
                screen = screens[case.screen, case.language]
                outcomes.append(score(provider.name, case, screen, provider.complete(user_prompt(case, screen))))
            results.extend(outcomes)
            print(_summary(outcomes), flush=True)
            if arguments.show_errors:
                for outcome in outcomes:
                    if not outcome.correct:
                        print(f"    {outcome.case_id}: {outcome.reply!r}", flush=True)
    arguments.out.write_text(json.dumps([outcome.model_dump() for outcome in results], ensure_ascii=False, indent=1))


if __name__ == "__main__":
    main()
