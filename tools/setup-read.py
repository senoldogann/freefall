# Reads for `setup.sh` what Apple's programs write. usage: setup-read.py phones <devicectl.json> [udid] | teams < <Xcode's settings>
# Lines with tabs between their parts.
import json
import plistlib
import re
import sys

OLDEST = [27, 2]


def plain(text):
    return " ".join(str(text).split())


def is_here(connection):
    """Whether the phone can be reached now, over whatever way."""
    return connection.get("transportType") is not None and connection.get("state") != "unavailable"


def missing(properties, wanted):
    """What keeps one iPhone from being used, one sentence each. `wanted` is the phone that was set up before."""
    connection = properties.get("connection", {})
    transport = connection.get("transportType")
    here = is_here(connection)
    is_paired = connection.get("pairingState") == "paired"
    mode = properties.get("state", {}).get("developerModeStatus")
    version = properties.get("software", {}).get("osVersionNumber", {})
    found = []
    # the first time this Mac gets to know the phone over a cable; after that the Wi-Fi does
    if not wanted and transport != "wired":
        found.append("connect it to this Mac with a cable")
    elif wanted and not here:
        found.append("connect it with a cable, or bring it into the Wi-Fi of this Mac")
    if not is_paired:
        found.append("unlock it and tap Trust")
    if (mode is not None and "enabled" not in mode) or (mode is None and here):
        found.append("turn on Developer Mode: Settings, Privacy & Security, Developer Mode")
    if version and version.get("components", [])[:2] < OLDEST:
        found.append(f"update it to iOS 27.2 or later, it has {plain(version.get('stringValue'))}")
    return found


def phones(path, wanted):
    with open(path, encoding="utf-8") as file:
        devices = json.load(file)["result"]["devices"]
    fit, unfit = [], []
    for device in devices:
        properties = device.get("properties", {})
        hardware = properties.get("hardware", {})
        kind = (hardware.get("productFamily"), hardware.get("osPlatform"), hardware.get("fidelity"))
        udid, model = str(hardware.get("udid", "")), str(hardware.get("productType", ""))
        if kind != ("iPhone", "iOS", "physical") or (wanted and udid != wanted):
            continue
        # both go into a file that a shell reads
        if not re.fullmatch(r"[0-9A-Fa-f-]+", udid) or not re.fullmatch(r"[A-Za-z0-9,]+", model):
            continue
        name = plain(properties.get("state", {}).get("name", "iPhone"))
        label = f"{name} ({plain(hardware.get('marketingName', model))})"
        lacks = missing(properties, wanted)
        is_away = not is_here(properties.get("connection", {}))
        (unfit if lacks else fit).append((udid, model, label, lacks, is_away))
    for udid, model, label, _, _ in fit:
        print("fit", udid, model, label, sep="\t")
    if not fit and unfit:
        # of two that lack as much, the one that is here comes closer
        _, _, label, lacks, _ = min(unfit, key=lambda phone: (len(phone[3]), phone[4]))
        for what in lacks:
            print("lacks", label, what, sep="\t")


def teams():
    accounts = plistlib.loads(sys.stdin.buffer.read()).get("IDEProvisioningTeamByIdentifier", {})
    found = {}
    for team in (team for of_account in accounts.values() for team in of_account):
        identifier = str(team.get("teamID", ""))
        if re.fullmatch(r"[A-Za-z0-9]+", identifier):
            found[identifier] = (bool(team.get("isFreeProvisioningTeam")), plain(team.get("teamName", "")))
    # paid ones first
    for identifier, (is_free, name) in sorted(found.items(), key=lambda team: team[1][0]):
        print(identifier, "free" if is_free else "paid", name, sep="\t")


if __name__ == "__main__":
    if sys.argv[1] == "phones":
        phones(sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else "")
    else:
        teams()
