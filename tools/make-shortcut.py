"""usage: make-shortcut.py <output.shortcut>

Builds and signs the "Freefall 5G" Apple Shortcut using `/usr/bin/shortcuts sign --mode anyone`.
When run on 5G (from Back Tap, Action Button, Control Center, Lock Screen or Home Screen):
1. Opens Freefall's split-tunnel packet reflector (`FreefallRoute`, 10.7.0.1/32 only) via `PrepareCellularIntent`.
2. If not yet connected (cold start on cellular without Wi-Fi): briefly pauses Cellular Data (~0.3 s), connects
   Freefall's local RemotePairing engine (`ConnectLocalIntent`), and immediately restores Cellular Data.
3. Starts Freefall listening (`TalkIntent`).
"""
import plistlib
import subprocess
import sys
import tempfile
import uuid
from pathlib import Path


def build_shortcut() -> dict:
    prep_uuid = str(uuid.uuid4()).upper()
    group_uuid = str(uuid.uuid4()).upper()
    return {
        "WFWorkflowClientVersion": "2605.0.5",
        "WFWorkflowHasOutputFallback": False,
        "WFWorkflowHasShortcutInputVariables": False,
        "WFWorkflowIcon": {
            "WFWorkflowIconGlyphNumber": 59722,
            "WFWorkflowIconStartColor": 4282601983,
        },
        "WFWorkflowImportQuestions": [],
        "WFWorkflowInputContentItemClasses": [],
        "WFWorkflowMinimumClientVersion": 900,
        "WFWorkflowMinimumClientVersionString": "900",
        "WFWorkflowOutputContentItemClasses": [],
        "WFWorkflowTypes": ["NCWidget", "WatchKit"],
        "WFWorkflowActions": [
            {
                "WFWorkflowActionIdentifier": "dev.freefall.app.PrepareCellularIntent",
                "WFWorkflowActionParameters": {
                    "UUID": prep_uuid,
                    "AppIntentDescriptor": {
                        "AppIntentIdentifier": "PrepareCellularIntent",
                        "BundleIdentifier": "dev.freefall.app",
                        "Name": "Freefall",
                        "TeamIdentifier": "79DZ4AA4DW",
                    },
                    "ShowWhenRun": False,
                },
            },
            {
                "WFWorkflowActionIdentifier": "is.workflow.actions.conditional",
                "WFWorkflowActionParameters": {
                    "GroupingIdentifier": group_uuid,
                    "WFControlFlowMode": 0,
                    "WFCondition": 4,
                    "WFConditionalActionString": "pause",
                    "WFInput": {
                        "Type": "Variable",
                        "Variable": {
                            "Value": {
                                "OutputName": "Freefall 5G tünelini aç",
                                "OutputUUID": prep_uuid,
                                "Type": "ActionOutput",
                            },
                            "WFSerializationType": "WFTextTokenAttachment",
                        },
                    },
                },
            },
            {
                "WFWorkflowActionIdentifier": "is.workflow.actions.cellulardata.set",
                "WFWorkflowActionParameters": {
                    "UUID": str(uuid.uuid4()).upper(),
                    "Operation": "Turn",
                    "OnValue": False,
                    "ShowWhenRun": False,
                },
            },
            {
                "WFWorkflowActionIdentifier": "dev.freefall.app.ConnectLocalIntent",
                "WFWorkflowActionParameters": {
                    "UUID": str(uuid.uuid4()).upper(),
                    "AppIntentDescriptor": {
                        "AppIntentIdentifier": "ConnectLocalIntent",
                        "BundleIdentifier": "dev.freefall.app",
                        "Name": "Freefall",
                        "TeamIdentifier": "79DZ4AA4DW",
                    },
                    "ShowWhenRun": False,
                },
            },
            {
                "WFWorkflowActionIdentifier": "is.workflow.actions.cellulardata.set",
                "WFWorkflowActionParameters": {
                    "UUID": str(uuid.uuid4()).upper(),
                    "Operation": "Turn",
                    "OnValue": True,
                    "ShowWhenRun": False,
                },
            },
            {
                "WFWorkflowActionIdentifier": "is.workflow.actions.conditional",
                "WFWorkflowActionParameters": {
                    "GroupingIdentifier": group_uuid,
                    "WFControlFlowMode": 2,
                },
            },
            {
                "WFWorkflowActionIdentifier": "dev.freefall.app.TalkIntent",
                "WFWorkflowActionParameters": {
                    "UUID": str(uuid.uuid4()).upper(),
                    "AppIntentDescriptor": {
                        "AppIntentIdentifier": "TalkIntent",
                        "BundleIdentifier": "dev.freefall.app",
                        "Name": "Freefall",
                        "TeamIdentifier": "79DZ4AA4DW",
                    },
                    "ShowWhenRun": False,
                },
            },
        ],
    }


def main() -> None:
    out = Path(sys.argv[1])
    out.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as tmp:
        raw = Path(tmp) / "raw.shortcut"
        raw.write_bytes(plistlib.dumps(build_shortcut(), fmt=plistlib.FMT_BINARY))
        subprocess.run(
            ["/usr/bin/shortcuts", "sign", "--mode", "anyone", "--input", str(raw), "--output", str(out)],
            check=True,
        )


if __name__ == "__main__":
    main()
