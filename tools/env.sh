# Sourced by the other tools: where things are on this Mac.
ROOT=${0:A:h:h}
source "$ROOT/tools/local.env"
# the identifier of the app: Apple gives it to one team only, so whoever signs with another names his own there. Cargo and Xcode get it from here
export FREEFALL_APP=${FREEFALL_APP:-dev.freefall.app}
CACHE=~/Library/Caches/freefall
# what mac/.cargo/config.toml says is right for this folder only and not for a worktree inside it
export CARGO_TARGET_DIR=$CACHE/target
FREEFALL=$CACHE/target/release/freefall
AGENT=~/Library/LaunchAgents/dev.freefall.service.plist
# With the folder before it: another program of this Mac may have "freefall serve" in its line, too
stop_service() { launchctl bootout gui/$(id -u) $AGENT 2>/dev/null; pkill -f "(Freefall|release)/freefall serve"; sleep 1; true }
# Gives the owner his voice and his service back, whatever happened in between.
start_service() { [ -n "$is_silent" ] && [ ! -e $CACHE/quiet ] && $FREEFALL rehearse aloud 2>/dev/null && sleep 1; pkill -f "target/release/freefall serve"
  # launchd may still be ending the one before, and takes no new one until then
  for i in {1..10}; do sleep 0.5; launchctl bootstrap gui/$(id -u) $AGENT 2>/dev/null; launchctl print gui/$(id -u)/dev.freefall.service > /dev/null 2>&1 && break; done; true }
# Builds voice/, which needs a newer Rust than Homebrew's and the target for the phone: rustup target add aarch64-apple-ios
build_voice() { (cd $ROOT/voice && PATH=~/.cargo/bin:$PATH IPHONEOS_DEPLOYMENT_TARGET=27.0 CARGO_TARGET_DIR=$CACHE/target-voice cargo +stable build --quiet "$@") }
# Builds engine/, the agent and the voice inside the app. usage: build_engine <target> [cargo arguments]
build_engine() { (cd $ROOT/engine && PATH=~/.cargo/bin:$PATH IPHONEOS_DEPLOYMENT_TARGET=27.0 CARGO_TARGET_DIR=$CACHE/target-engine cargo +stable build --quiet --release --target "$@") }
# Builds route/, the engine inside the app's tunnel. usage: build_route <target>
build_route() { (cd $ROOT/route && PATH=~/.cargo/bin:$PATH IPHONEOS_DEPLOYMENT_TARGET=27.0 CARGO_TARGET_DIR=$CACHE/target-route cargo +stable build --quiet --release --target $1) }
# Builds tailnet/, the private network inside it. Go fetches the version that its go.mod asks for. usage: build_tailnet iphoneos|iphonesimulator
build_tailnet() {
  local sdk=$(xcrun --sdk $1 --show-sdk-path) out=$CACHE/target-tailnet/$1 flags
  [ $1 = iphoneos ] && flags="-miphoneos-version-min=27.0" || flags="-mios-simulator-version-min=27.0"
  # what no phone of an owner needs
  local without=ts_omit_portmapper,ts_omit_aws,ts_omit_kube,ts_omit_ssh,ts_omit_taildrop,ts_omit_drive,ts_omit_tpm,ts_omit_webclient,ts_omit_acme,ts_omit_desktop_sessions,ts_omit_systray,ts_omit_capture,ts_omit_completion,ts_omit_cliconndiag
  mkdir -p $out
  (cd $ROOT/tailnet && GOTOOLCHAIN=auto CGO_ENABLED=1 GOOS=ios GOARCH=arm64 CC=$(xcrun --sdk $1 -f clang) CGO_CFLAGS="-isysroot $sdk -arch arm64 $flags" CGO_LDFLAGS="-isysroot $sdk -arch arm64" \
    go build -buildmode=c-archive -tags ios,$without -ldflags "-w -s" -trimpath -o $out/libfreefall_tailnet.a .)
}
# Between eleven at night and nine in the morning tests make no sound, and at any hour while $CACHE/quiet exists.
be_quiet() { local hour=$(date +%-H); if [ $hour -ge 23 -o $hour -lt 9 -o -e $CACHE/quiet ]; then $FREEFALL rehearse silent && is_silent=1 && sleep 1.5; fi }
trap start_service EXIT
# without an end of its own a script would go on after it was told to stop
trap "exit 130" INT TERM
