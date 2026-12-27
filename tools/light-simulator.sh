#!/bin/zsh
# Runs a command with an iPhone simulator of its own that takes a quarter of the memory, and removes it afterwards, whatever happens.
# usage: light-simulator.sh <what to leave on, separated by commas, or nothing> <command> [arguments]
# The command finds the simulator, already started, in $SIMULATOR. For any project: light-simulator.sh nothing xcrun simctl install ...
#
# Most of what a simulator runs is for Siri, Spotlight, iCloud, widgets and the like. simslim switches these services off inside the new simulator
# only; no other simulator, no setting of the Mac and no phone is touched. `simslim profiles` names what can be left on: "widgets" for Live Activities,
# "pim" for contacts and calendar. Measured on a MacBook Air M4 (2026-12-27, iOS 27.2): 0.67 instead of 2.79 GB, 86 instead of 277 processes.
# To undo all of it: rm -r ~/Library/Caches/light-simulator
[ $# -ge 2 ] || { sed -n 3,4p $0; exit 2; }
keep=$1; shift
# read before it was used; another version is looked at first
version=ae5ad00fd5579ee30a457a8c340be05cf0dff62e
tools=~/Library/Caches/light-simulator/$version
[ -x $tools/simslim ] || GOBIN=$tools go install github.com/mobai-app/simslim/cmd/simslim@$version || exit 1

# what a run left behind that was killed
xcrun simctl list devices | sed -nE 's/^ *light-([0-9]+) \(([0-9A-F-]{36})\).*/\1 \2/p' | while read -r run id; do
  kill -0 $run 2>/dev/null || { xcrun simctl shutdown $id 2>/dev/null; xcrun simctl delete $id; }
done

runtime=$(xcrun simctl list runtimes -j | python3 -I -c 'import json, sys; print([r["identifier"] for r in json.load(sys.stdin)["runtimes"] if r["isAvailable"] and ".iOS-" in r["identifier"]][-1])') || exit 1
export SIMULATOR=$(xcrun simctl create light-$$ com.apple.CoreSimulator.SimDeviceType.iPhone-17-Pro $runtime) || exit 1
trap 'xcrun simctl shutdown $SIMULATOR 2>/dev/null; xcrun simctl delete $SIMULATOR' EXIT
trap 'exit 130' INT TERM
except=(); [ $keep = nothing ] || except=(--except $keep)
$tools/simslim on $SIMULATOR --no-boot $except > /dev/null || exit 1
xcrun simctl boot $SIMULATOR && xcrun simctl bootstatus $SIMULATOR > /dev/null || exit 1
"$@"
