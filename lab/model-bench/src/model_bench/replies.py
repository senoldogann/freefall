"""Exports the prompts for a model that has no API here, and scores the replies it wrote to a file.

`model-bench-replies export prompts.json`   then   `model-bench-replies score name replies.json`
"""

import argparse
import json
from pathlib import Path

from pydantic import TypeAdapter

from model_bench.cli import load_cases, load_screens
from model_bench.domain import SYSTEM_PROMPT, Completion, score, user_prompt


def _export(path: Path) -> None:
    screens = load_screens()
    prompts = [{"id": case.id, "prompt": user_prompt(case, screens[case.screen, case.language])} for case in load_cases()]
    path.write_text(json.dumps({"system": SYSTEM_PROMPT, "prompts": prompts}, ensure_ascii=False, indent=1))


def _score(name: str, path: Path) -> None:
    screens = load_screens()
    replies = TypeAdapter(dict[str, str]).validate_json(path.read_bytes())
    outcomes = [
        score(
            name,
            case,
            screens[case.screen, case.language],
            Completion(text=replies[case.id], first_token_ms=0, total_ms=0, prompt_tokens=0, output_tokens=0),
        )
        for case in load_cases()
    ]
    correct = sum(outcome.correct for outcome in outcomes)
    print(f"{name}: correct {correct}/{len(outcomes)}")
    for outcome in outcomes:
        if not outcome.correct:
            print(f"    {outcome.case_id}: {outcome.reply!r}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    export = commands.add_parser("export")
    export.add_argument("path", type=Path)
    scoring = commands.add_parser("score")
    scoring.add_argument("name")
    scoring.add_argument("path", type=Path)
    arguments = parser.parse_args()
    if arguments.command == "export":
        _export(arguments.path)
    else:
        _score(arguments.name, arguments.path)


if __name__ == "__main__":
    main()
