"""Runs tasks on a simulator with the built runner and prints what each one took.

usage: FREEFALL_TOKEN=... run_tasks.py --simulator UDID --derived-data DIR --model claude-haiku-5-5 [--forget] TASK...
"""

import argparse
import json
import os
import subprocess
from pathlib import Path

PROJECT = Path(__file__).resolve().parents[1] / "phone" / "Freefall.xcodeproj"


def summary(line: dict[str, object]) -> str:
    steps = line["steps"]
    assert isinstance(steps, list)
    total, thinking = float(str(line["totalMs"])), sum(step["thinkMs"] for step in steps)
    mark = "OK  " if line["succeeded"] else "FAIL"
    source = "memory" if line["usedSkill"] else "model "
    head = (
        f"{mark} {total / 1000:5.1f} s  {source} calls={line['modelCalls']:<2} steps={len(steps):<2} "
        f"think={thinking / 1000:4.1f} s  {line['task']} -> {line['outcome']}"
    )
    details = [
        f"        {step['action'][:70]:70} think {step['thinkMs']:5.0f}  act {step['actMs']:5.0f}  settle {step['settleMs']:5.0f}"
        for step in steps
    ]
    return "\n".join([head, *details])


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--simulator", help="UDID of a simulator")
    parser.add_argument("--phone", help="UDID of a real iPhone")
    parser.add_argument("--reach", choices=("everything", "look-only"), default="everything")
    parser.add_argument("--only-apps", default="", help="bundle ids, comma separated; nothing else can be opened")
    parser.add_argument("--derived-data", required=True)
    parser.add_argument("--model", required=True)
    parser.add_argument("--brain", default="ws://127.0.0.1:47811")
    parser.add_argument("--forget", action="store_true", help="start without learned tasks")
    parser.add_argument("--from-home", action="store_true", help="close the test apps before every task")
    parser.add_argument("--log", type=Path, required=True)
    parser.add_argument("tasks", nargs="+")
    arguments = parser.parse_args()
    environment = os.environ | {
        "TEST_RUNNER_FREEFALL_BRAIN": arguments.brain,
        "TEST_RUNNER_FREEFALL_TOKEN": os.environ["FREEFALL_TOKEN"],
        "TEST_RUNNER_FREEFALL_MODEL": arguments.model,
        "TEST_RUNNER_FREEFALL_TASKS": json.dumps(arguments.tasks, ensure_ascii=False),
        "TEST_RUNNER_FREEFALL_FORGET": "1" if arguments.forget else "0",
        "TEST_RUNNER_FREEFALL_FROM_HOME": "1" if arguments.from_home else "0",
        "TEST_RUNNER_FREEFALL_REACH": arguments.reach,
        "TEST_RUNNER_FREEFALL_ONLY_APPS": arguments.only_apps,
        "TEST_RUNNER_FREEFALL_TRACE": "1",
    }
    if bool(arguments.simulator) == bool(arguments.phone):
        raise SystemExit("give either --simulator or --phone")
    if arguments.phone and arguments.from_home:
        raise SystemExit("--from-home ends apps; it is only for a test simulator")
    destination = (
        f"platform=iOS Simulator,id={arguments.simulator}" if arguments.simulator else f"platform=iOS,id={arguments.phone}"
    )
    command = [
        "xcodebuild", "test-without-building", "-project", str(PROJECT), "-scheme", "Freefall",
        "-destination", destination, "-derivedDataPath", arguments.derived_data,
        "-only-testing:FreefallRunner/AgentRun/testRunTasks",
    ]  # fmt: skip
    with arguments.log.open("w") as log:
        code = subprocess.run(command, env=environment, stdout=log, stderr=subprocess.STDOUT, check=False).returncode
    lines = arguments.log.read_text(errors="replace").splitlines()
    for line in lines:
        if line.startswith("FREEFALL "):
            print(summary(json.loads(line.removeprefix("FREEFALL "))))
    if code != 0:
        print(f"xcodebuild exited with {code}")
        print("\n".join(line[:300] for line in lines if "error:" in line))


if __name__ == "__main__":
    main()
