#!/usr/bin/env python3
"""Makes what the browser is sent from the files with the right answers: a salted hash stands in the place of each.

    python3 benchmark/make_content.py
"""
import hashlib
import json
import pathlib
import re
import sys
import unicodedata

HERE = pathlib.Path(__file__).resolve().parent
KINDS = ("one", "many", "text", "order", "match")


def plain(text):
    """The one form in which written answers are compared. exam/rules.js has the same."""
    text = unicodedata.normalize("NFC", text).lower()
    text = re.sub(r"\s+", " ", text).strip()
    return re.sub(r"([0-9]),(?=[0-9])", r"\1.", text)


def is_strings(value):
    return isinstance(value, list) and len(value) > 0 and all(isinstance(v, str) for v in value)


def answers(question):
    """Every answer that counts, each in the form that is hashed."""
    kind, right, options = question["kind"], question["right"], question.get("options")
    where = f"question {question['n']}"

    def need(holds, what):
        if not holds:
            sys.exit(f"{where}: {what}")

    if kind == "text":
        need(not options, "a text question has no options")
        need(is_strings(right), "right is an array of all spellings that count")
        return sorted({plain(spelling) for spelling in right})
    if kind == "match":
        need(isinstance(options, dict) and is_strings(options.get("left")) and is_strings(options.get("right")),
             'options is {"left": [..], "right": [..]}')
        need(isinstance(right, dict) and sorted(right) == sorted(options["left"]), "right has one entry for each left")
        need(all(value in options["right"] for value in right.values()), "right names something that is not an option")
        return [sorted([left, value] for left, value in right.items())]
    need(is_strings(options) and len(set(options)) == len(options), "options are strings, each once")
    if kind == "one":
        need(right in options, "right is one of the options, letter for letter")
        return [right]
    need(is_strings(right) and len(set(right)) == len(right) and set(right) <= set(options), "right is some of the options")
    if kind == "many":
        return [sorted(right)]
    need(sorted(right) == sorted(options), "right is all the options in their right order")
    return [right]


def is_number(value):
    return isinstance(value, (int, float)) or (isinstance(value, str) and re.fullmatch(r"-?[0-9]+(\.[0-9]+)?", value) is not None)


def check_material(exam, page):
    text = page.get("text", [])
    if len(text) > 1 and any(re.match(r"\s*\(?[0-9]+[.)]\s", paragraph) for paragraph in text):
        sys.exit(f"{exam}: the exam hall numbers the paragraphs, leave the numbers out")
    table = page.get("table", {})
    if "as" in table:
        if table["as"] not in ("bars", "lines"):
            sys.exit(f'{exam}: a table is shown "as" bars or lines')
        rows = table["rows"]
        if not rows or not all(len(row) == len(table["head"]) >= 2 and all(is_number(v) for v in row[1:]) for row in rows):
            sys.exit(f"{exam}: a chart has in each row a name and then numbers, one for each head")


def hashed(exam):
    salt = f"arena:{exam['id']}"
    numbers = [q["n"] for page in exam["pages"] for q in page["questions"]]
    if len(set(numbers)) != len(numbers) or not all(isinstance(n, int) and 1 <= n <= 40 for n in numbers):
        sys.exit(f"{exam['id']}: n goes from 1 to 40 through the whole exam, each once")

    def question(q):
        if q["kind"] not in KINDS:
            sys.exit(f"question {q['n']}: no kind {q['kind']!r}")
        if not (isinstance(q["points"], int) and q["points"] > 0):
            sys.exit(f"question {q['n']}: points are a positive whole number")
        hashes = [
            hashlib.sha256(f"{salt}\n{q['n']}\n{json.dumps(a, ensure_ascii=False, separators=(',', ':'))}".encode()).hexdigest()
            for a in answers(q)
        ]
        return {**{key: value for key, value in q.items() if key != "right"}, "hashes": hashes}

    for page in exam["pages"]:
        check_material(exam["id"], page)
    pages = [{**page, "questions": [question(q) for q in page["questions"]]} for page in exam["pages"]]
    return {**exam, "salt": salt, "pages": pages}


def write(name, content):
    (HERE / "arena" / "content" / name).write_text(json.dumps(content, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")


def read(name):
    return json.loads((HERE / "answers" / name).read_text(encoding="utf-8"))


def main():
    write("exams.json", [hashed(exam) for exam in read("exams.json")])
    course = read("course.json")
    write("course.json", {**course, "lessons": [{**lesson, "exam": hashed(lesson["exam"])} for lesson in course["lessons"]]})


if __name__ == "__main__":
    main()
