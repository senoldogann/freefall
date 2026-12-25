"""Renews mac/src/core/private-apps.txt, the apps whose use Freefall never writes down.

The App Store knows what kind an app is, the phone does not tell. So the ids come from Apple's public charts of the
countries the owner lives in and comes from: everything about money, medicine and health, and of the other kinds what its
name gives away as health, faith or dating. An app that has left the charts stays in the list.
Usage: python3 -I tools/private-apps.py
"""

import json
import pathlib
import re
import time
import urllib.request

COUNTRIES = ("fi", "tr")
WHOLE_KINDS = {6015: "money", 6020: "medicine", 6013: "health"}
BY_NAME = {6012: "lifestyle", 6005: "social", 6006: "reference"}
TELLING = re.compile(
    r"health|terveys|sağlık|period|cycle|pregnan|raskau|hamile|gebelik|fertil|doctor|doktor|therapy|terapi|mental"
    r"|quran|qur'an|kuran|namaz|ezan|azan|adhan|prayer|muslim|islam|ayah|ayet|zikir|dhikr|\bdua|bible|raamattu|church|kirkko|christian"
    r"|dating|flirt|flört|arkadaşlık|tinder|bumble|hinge|grindr|badoo|happn",
    re.IGNORECASE,
)
FILE = pathlib.Path(__file__).parent.parent / "mac/src/core/private-apps.txt"


def chart(country: str, genre: int) -> list[tuple[str, str]]:
    url = f"https://itunes.apple.com/{country}/rss/topfreeapplications/limit=100/genre={genre}/json"
    with urllib.request.urlopen(url, timeout=20) as reply:
        entries = json.load(reply)["feed"]["entry"]
    time.sleep(1)
    return [(entry["id"]["attributes"]["im:bundleId"], entry["im:name"]["label"]) for entry in entries]


def main() -> None:
    ids = {line for line in FILE.read_text(encoding="utf-8").splitlines() if not line.startswith("#")}
    ids |= {app for genre in WHOLE_KINDS for country in COUNTRIES for app, _ in chart(country, genre)}
    ids |= {app for genre in BY_NAME for country in COUNTRIES for app, name in chart(country, genre) if TELLING.search(name)}
    head = f"# Made by tools/private-apps.py from Apple's public charts of {', '.join(COUNTRIES)} on {time.strftime('%Y-%m-%d')}.\n"
    FILE.write_text(head + "\n".join(sorted(ids)) + "\n", encoding="utf-8")
    print(f"{len(ids)} apps in {FILE}")


if __name__ == "__main__":
    main()
