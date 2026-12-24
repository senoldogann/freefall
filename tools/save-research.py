"""Turns the reports of a research workflow into notes with their sources. usage: save-research.py journal.jsonl folder date"""

import json
import sys
from pathlib import Path


def note(topic: str, date: str, report: dict[str, object]) -> str:
    lines = [f"# {topic}", "", f"Researched {date}. Every claim names its source; `unclear` means the sources did not settle it.", "", str(report["summary"]), "", "## Recommendation", "", str(report["recommendation"]), "", "## Findings", ""]
    for finding in report["findings"]:
        load = ", the plan rests on it" if finding["bears_load"] else ""
        lines += [f"- **{finding['claim']}** ({finding['certainty']}, {finding['kind']}, {finding['date']}{load})", f"  {finding['evidence']}", f"  Source: {finding['source']}"]
    lines += ["", "## Options", ""]
    lines += [f"- **{option['name']}** ({option['verdict']}): {option['how']} Gains: {option['gains']} Risks: {option['risks']} Needs: {option['needs']}" for option in report["options"]]
    lines += ["", "## Experiments", ""]
    lines += [f"- {experiment['question']} Steps: {experiment['steps']} Passes if: {experiment['pass_if']}" for experiment in report["experiments"]]
    lines += ["", "## Open questions", ""] + [f"- {question}" for question in report["open_questions"]]
    return "\n".join(lines) + "\n"


def main() -> None:
    journal, folder, date = Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3]
    labels: dict[str, str] = {}
    for line in journal.read_text().splitlines():
        entry = json.loads(line)
        if entry["type"] == "started":
            labels[entry["key"]] = entry["label"]
        elif entry["type"] == "result" and labels.get(entry["key"], "").startswith("research:") and entry.get("result"):
            topic = labels[entry["key"]].removeprefix("research:")
            (folder / f"{date}-{topic}.md").write_text(note(topic, date, entry["result"]))
            print(topic)


if __name__ == "__main__":
    main()
