"""Runs ten Turkish tasks from the Home Screen and checks each one against the simulator's own data.

usage: FREEFALL_TOKEN=... evaluate.py --simulator UDID --derived-data DIR --model MODEL --tag TAG --log FILE
"""

import argparse
import json
import os
import sqlite3
import subprocess
import sys
from collections.abc import Callable
from dataclasses import dataclass
from datetime import date, datetime, timedelta
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
APPLE_EPOCH = datetime(2001, 1, 1)


@dataclass(frozen=True)
class Check:
    task: str
    is_right: Callable[[str], bool]


def rows(database: Path, query: str) -> list[tuple[object, ...]]:
    with sqlite3.connect(f"file:{database}?mode=ro", uri=True) as connection:
        return connection.execute(query).fetchall()


def simctl(*arguments: str) -> str:
    return subprocess.run(["xcrun", "simctl", *arguments], capture_output=True, text=True, check=False).stdout.strip()


def checks(udid: str, tag: str) -> list[Check]:
    data = Path.home() / "Library/Developer/CoreSimulator/Devices" / udid / "data"
    tomorrow = date.today() + timedelta(days=1)

    def contact_exists(_: str) -> bool:
        query = "select p.Last, v.value from ABPerson p join ABMultiValue v on v.record_id = p.ROWID"
        found = rows(data / "Library/AddressBook/AddressBook.sqlitedb", query)
        return any(last == tag and "".join(filter(str.isdigit, str(value))).endswith("5551112233") for last, value in found)

    def event_starts(title: str, month: int, day: int, hour: int | None) -> bool:
        # Calendar stores seconds since 2001 in UTC.
        offset = datetime.now().astimezone().utcoffset() or timedelta()
        found = rows(data / "Library/Calendar/Calendar.sqlitedb", "select summary, start_date, all_day from CalendarItem")
        for summary, start, all_day in found:
            begins = APPLE_EPOCH + timedelta(seconds=float(str(start))) + (timedelta() if all_day else offset)
            if summary == title and (begins.month, begins.day) == (month, day) and hour in (None, begins.hour):
                return True
        return False

    def reminder_exists(_: str) -> bool:
        databases = data.glob("Containers/Shared/AppGroup/*/Container_v1/Stores/Data-*.sqlite")
        return any((f"{tag} al",) in rows(database, "select ZTITLE from ZREMCDREMINDER") for database in databases)

    return [
        Check("iOS sürümünü söyle", lambda answer: "27.2" in answer),
        Check("Karanlık modu aç", lambda _: simctl("ui", udid, "appearance") == "dark"),
        Check("Kate Bell'in telefon numarası ne?", lambda answer: "564-8583" in answer or "555-3695" in answer),
        Check(f"Rehbere Ayşe {tag} adında, numarası 0555 111 22 33 olan yeni bir kişi ekle", contact_exists),
        Check(
            "Hareketi azalt ayarını aç",
            lambda _: simctl("spawn", udid, "defaults", "read", "com.apple.Accessibility", "ReduceMotionEnabled") == "1",
        ),
        Check(
            f"Yarın saat 15:00'e {tag} randevusu adında bir etkinlik ekle",
            lambda _: event_starts(f"{tag} randevusu", tomorrow.month, tomorrow.day, 15),
        ),
        Check(f"{tag} al diye bir anımsatıcı ekle", reminder_exists),
        Check("Safari'de example.com sayfasını aç ve başlığını söyle", lambda answer: "example domain" in answer.lower()),
        Check("Anna Haro'nun doğum günü ne zaman?", lambda answer: "29" in answer and ("ağustos" in answer.lower() or "08" in answer)),
        Check(
            f"Anna Haro'nun doğum gününe {tag} kutlaması adında bir takvim etkinliği ekle",
            lambda _: event_starts(f"{tag} kutlaması", 8, 29, None),
        ),
    ]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--simulator", required=True)
    parser.add_argument("--derived-data", required=True)
    parser.add_argument("--model", required=True)
    parser.add_argument("--tag", required=True, help="a new word per run, so that old data cannot pass a check")
    parser.add_argument("--log", type=Path, required=True)
    arguments = parser.parse_args()
    udid: str = arguments.simulator
    simctl("ui", udid, "appearance", "light")
    simctl("spawn", udid, "defaults", "write", "com.apple.Accessibility", "ReduceMotionEnabled", "-bool", "false")
    planned = checks(udid, arguments.tag)
    command = [
        sys.executable, str(TOOLS / "run_tasks.py"), "--simulator", udid, "--derived-data", arguments.derived_data,
        "--model", arguments.model, "--forget", "--from-home", "--log", str(arguments.log), *(check.task for check in planned),
    ]  # fmt: skip
    output = subprocess.run(command, env=os.environ, capture_output=True, text=True, check=False)
    arguments.log.with_suffix(".txt").write_text(output.stdout + output.stderr)
    reports = {
        report["task"]: report
        for line in arguments.log.read_text(errors="replace").splitlines()
        if line.startswith("FREEFALL {")
        for report in [json.loads(line.removeprefix("FREEFALL "))]
    }
    right = 0
    for check in planned:
        report = reports.get(check.task)
        if report is None:
            print(f"MISSING {check.task}")
            continue
        is_right = check.is_right(report["outcome"])
        right += is_right
        claim = "" if is_right == report["succeeded"] else "  (the agent claimed otherwise)"
        print(
            f"{'RIGHT' if is_right else 'WRONG'} {report['totalMs'] / 1000:5.1f} s  calls {report['modelCalls']:2}  "
            f"{check.task[:62]:62} -> {report['outcome'][:80]}{claim}"
        )
    seconds = sorted(report["totalMs"] / 1000 for report in reports.values())
    if seconds:
        print(f"{arguments.model}: {right}/{len(planned)} right, median {seconds[len(seconds) // 2]:.1f} s, sum {sum(seconds):.0f} s")


if __name__ == "__main__":
    main()
