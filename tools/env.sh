# Sourced by the other tools: where things are on this Mac.
ROOT=${0:A:h:h}
source "$ROOT/tools/local.env"
CACHE=~/Library/Caches/freefall
FREEFALL=$CACHE/target/release/freefall
AGENT=~/Library/LaunchAgents/dev.freefall.service.plist
stop_service() { launchctl bootout gui/$(id -u) $AGENT 2>/dev/null; pkill -f "freefall serve"; sleep 1; true }
