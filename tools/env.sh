# Sourced by the other tools: where things are on this Mac.
ROOT=${0:A:h:h}
source "$ROOT/tools/local.env"
CACHE=~/Library/Caches/freefall
# what mac/.cargo/config.toml says is right for this folder only and not for a worktree inside it
export CARGO_TARGET_DIR=$CACHE/target
FREEFALL=$CACHE/target/release/freefall
AGENT=~/Library/LaunchAgents/dev.freefall.service.plist
stop_service() { launchctl bootout gui/$(id -u) $AGENT 2>/dev/null; pkill -f "freefall serve"; sleep 1; true }
# Gives the owner his voice and his service back, whatever happened in between.
start_service() { [ -n "$is_silent" ] && [ ! -e $CACHE/quiet ] && $FREEFALL rehearse aloud 2>/dev/null && sleep 1; pkill -f "target/release/freefall serve"; sleep 0.5; launchctl bootstrap gui/$(id -u) $AGENT 2>/dev/null; true }
# Builds engine/ for the phone, with voice/ and mac/ in it
build_engine() { (cd $ROOT/engine && PATH=~/.cargo/bin:$PATH IPHONEOS_DEPLOYMENT_TARGET=27.0 CARGO_TARGET_DIR=$CACHE/target-engine cargo +stable build --quiet "$@") }
# Builds voice/, which needs a newer Rust than Homebrew's and the target for the phone: rustup target add aarch64-apple-ios
build_voice() { (cd $ROOT/voice && PATH=~/.cargo/bin:$PATH IPHONEOS_DEPLOYMENT_TARGET=27.0 CARGO_TARGET_DIR=$CACHE/target-voice cargo +stable build --quiet "$@") }
# Between eleven at night and nine in the morning tests make no sound, and at any hour while $CACHE/quiet exists.
be_quiet() { local hour=$(date +%-H); if [ $hour -ge 23 -o $hour -lt 9 -o -e $CACHE/quiet ]; then $FREEFALL rehearse silent && is_silent=1 && sleep 1.5; fi }
trap start_service EXIT
# without an end of its own a script would go on after it was told to stop
trap "exit 130" INT TERM
