"""Writes phone/Runner/apps.json: the apps of a simulator runtime with their English and Turkish names.

usage: app_catalog.py <simulator runtime root> <output file>
"""

import json
import plistlib
import sys
from pathlib import Path

NAME_KEYS = ("CFBundleDisplayName", "CFBundleName")
LANGUAGES = ("en", "tr")


def localized_names(app: Path) -> list[str]:
    names: list[str] = []
    for language in LANGUAGES:
        for strings in sorted((app / f"{language}.lproj").glob("InfoPlist*.strings")):
            table = plistlib.loads(strings.read_bytes())
            names += [str(table.get(key, "")) for key in NAME_KEYS]
    info = plistlib.loads((app / "Info.plist").read_bytes())
    names += [str(info.get(key, "")) for key in NAME_KEYS]
    return list(dict.fromkeys(name for name in names if name))


def is_visible(app: Path) -> bool:
    return "hidden" not in plistlib.loads((app / "Info.plist").read_bytes()).get("SBAppTags", [])


def main() -> None:
    root, output = Path(sys.argv[1]), Path(sys.argv[2])
    apps = [
        {"bundleID": plistlib.loads((app / "Info.plist").read_bytes())["CFBundleIdentifier"], "names": localized_names(app)}
        for app in sorted(root.glob("Applications/*.app"))
        if (app / "Info.plist").exists() and is_visible(app)
    ]
    output.write_text(json.dumps({"apps": apps}, ensure_ascii=False, indent=1))
    print(f"{len(apps)} apps -> {output}")


if __name__ == "__main__":
    main()
