#!/bin/zsh
# Sets Freefall up: checks the Mac, finds the phone and the team, writes tools/local.env, builds and installs. A second run does the
# same again. usage: tools/setup.sh, with the iPhone on a cable
ROOT=${0:A:h:h}
CACHE=~/Library/Caches/freefall
settings=$ROOT/tools/local.env
# where rustup puts itself, also in a terminal that was open before it came
export PATH=$PATH:$HOME/.cargo/bin

fail() { print -r -- "$1" >&2; exit 1 }

# One of the lines, asked for by number if there are several. usage: choose <question> <line to show>...
choose() {
  local question=$1 answer number; shift
  if (( $# == 1 )); then chosen=1; return; fi
  print -r -- "$question"
  for (( number = 1; number <= $#; number++ )); do print -r -- "  $number) ${@[number]}"; done
  while true; do
    print -n "Number: "
    read -r answer || fail "Nothing was chosen."
    [[ $answer == <1-> ]] && (( answer <= $# )) && break
  done
  chosen=$answer
}

# MARK: what has to be there before anything can be looked for

[ "$(uname -m)" = arm64 ] || fail "Freefall is built on a Mac with Apple silicon. This one says it is not (a terminal that runs under Rosetta says so, too)."
unaccepted="Xcode's licence is not accepted yet: sudo xcodebuild -license accept"
if ! xcode=$(xcodebuild -version 2>&1); then
  [[ $xcode == *license* ]] && fail $unaccepted
  fail "Xcode is Apple's program that builds apps. Get 27.2 or later from the App Store, then: sudo xcode-select -s /Applications/Xcode.app"
fi
version=${${(f)xcode}[1]#Xcode }
autoload -Uz is-at-least
is-at-least 27.2 $version || fail "Xcode $version is chosen, and 27.2 or later is needed. Get it from the App Store or developer.apple.com, then choose it with: sudo xcode-select -s <its path>"
if ! said=$(xcrun clang --version 2>&1) && [[ $said == *license* ]]; then fail $unaccepted; fi
xcodebuild -checkFirstLaunchStatus >/dev/null 2>&1 || fail "Xcode has not finished its first start: sudo xcodebuild -runFirstLaunch"

# MARK: what was set up before

unset FREEFALL_PHONE FREEFALL_MODEL FREEFALL_TEAM FREEFALL_APP FREEFALL_PROJECT
is_new=1
if [ -f $settings ]; then source $settings || fail "tools/local.env cannot be read."; is_new=; fi

# MARK: the phone

work=$(mktemp -d) || fail "Cannot make a temporary folder."
# one known file and the folder, which is then empty
trap 'rm -f ${work:?}/devices.json; rmdir ${work:?}' EXIT
xcrun devicectl list devices --json-output $work/devices.json >/dev/null 2>&1 || fail "xcrun devicectl cannot list the devices. Run it by hand to see why: xcrun devicectl list devices"
found=$(python3 -I $ROOT/tools/setup-read.py phones $work/devices.json $FREEFALL_PHONE) || fail "Cannot read what xcrun devicectl says about the devices."
phones=(${(M)${(f)found}:#fit$'\t'*})
if (( ! $#phones )); then
  [ -n "$found" ] || fail "No iPhone was found${FREEFALL_PHONE:+ with the UDID in tools/local.env}. Connect it with a cable, unlock it and tap Trust, then run this again."
  print -r -- "The iPhone is not ready yet:" >&2
  for line in ${(f)found}; do parts=("${(@ps:\t:)line}"); print -r -- "  $parts[2]: $parts[3]" >&2; done
  fail "Then run this again."
fi
names=()
for line in $phones; do names+=("${line##*$'\t'}"); done
choose "Which iPhone?" $names
parts=("${(@ps:\t:)phones[chosen]}")
udid=$parts[2] model=$parts[3]
print -r -- "iPhone: $parts[4]"

# MARK: the team

found=$(defaults export com.apple.dt.Xcode - 2>/dev/null | python3 -I $ROOT/tools/setup-read.py teams) || fail "Cannot read Xcode's settings."
teams=(${(f)found})
if [ -n "$FREEFALL_TEAM" ]; then
  team=$FREEFALL_TEAM
  kind=paid
  for line in $teams; do parts=("${(@ps:\t:)line}"); [ $parts[1] = $team ] && kind=$parts[2]; done
else
  (( $#teams )) || fail "Xcode knows no Apple account. Open Xcode, Settings, Accounts, sign in (a free Apple Account is enough), then run this again."
  names=()
  for line in $teams; do parts=("${(@ps:\t:)line}"); names+=("$parts[3] ($parts[1], $parts[2] account)"); done
  choose "Which team signs the app?" $names
  parts=("${(@ps:\t:)teams[chosen]}")
  team=$parts[1] kind=$parts[2]
fi
print -r -- "Team: $team, $kind account"
# Apple signs no tunnel for a free account, so its app is built without one
project=${FREEFALL_PROJECT:-project.yml}
if [ -z "$FREEFALL_PROJECT" ] && [ $kind = free ]; then project=free.yml; fi

# MARK: the tools

lacking=() fetch=() installs=()
# usage: need <what it is> <the command that installs it>
need() { lacking+=("$1"); installs+=("$2") }
brewed() {
  (( $+commands[$1] )) && return
  need "$1: $2" "brew install $1"
  (( $+commands[brew] )) || fetch=("Homebrew, which installs other programs: get it at https://brew.sh")
}
brewed xcodegen "makes the Xcode project"
[ $project = free.yml ] || brewed go "the Go compiler, for the app's tunnel"
if (( $+commands[rustup] )); then
  if ! rustup toolchain list 2>/dev/null | grep -q '^stable'; then
    need "Rust's stable toolchain" "rustup toolchain install stable"
    need "Rust for the iPhone" "rustup target add aarch64-apple-ios --toolchain stable"
  elif ! rustup target list --installed --toolchain stable 2>/dev/null | grep -qx aarch64-apple-ios; then
    need "Rust for the iPhone" "rustup target add aarch64-apple-ios --toolchain stable"
  fi
else
  fetch+=("rustup, which brings the Rust compiler: get it at https://rustup.rs")
fi
xcrun metal --version >/dev/null 2>&1 || need "Apple's Metal compiler, for the app's pictures" "xcodebuild -downloadComponent MetalToolchain"

if (( $#fetch + $#lacking )); then
  print "Missing:"
  for line in $fetch $lacking; do print -r -- "  $line"; done
  (( ! $#fetch )) || fail "Get what has an address above, then run this again. The rest it can install itself."
  print "These commands install it:"
  for line in $installs; do print -r -- "  $line"; done
  print -n "Run them now? [y/N] "
  read -r answer
  [[ $answer == [yY]* ]] || fail "Nothing was installed. Run them yourself, then this again."
  for line in $installs; do ${=line} || fail "This failed: $line"; done
fi

# MARK: tools/local.env, whole or not at all. Lines that are there stay

added=()
[ -n "$FREEFALL_PHONE" ] || added+=("FREEFALL_PHONE=$udid")
[ -n "$FREEFALL_MODEL" ] || added+=("FREEFALL_MODEL=$model")
[ -n "$FREEFALL_TEAM" ] || added+=("FREEFALL_TEAM=$team")
# never into a file from before: a second app would be installed beside the first
[ -n "$is_new" ] && added+=("FREEFALL_APP=app.freefall.${team:l}")
[ -z "$FREEFALL_PROJECT" ] && [ $project = free.yml ] && added+=("FREEFALL_PROJECT=free.yml")
if (( $#added )); then
  new=$settings.new
  {
    if [ -z "$is_new" ]; then cat $settings && { [ -z "$(tail -c1 $settings)" ] || print }; fi && print -rl -- $added
  } > $new && mv $new $settings || fail "Cannot write tools/local.env."
fi
[ -n "$is_new$FREEFALL_APP" ] || print "tools/local.env names no FREEFALL_APP, so the app is dev.freefall.app. Apple gives that one to a single team."

# MARK: build and install

mkdir -p $CACHE || fail "Cannot make $CACHE."
# usage: step <what> <name of its log> <command>...
step() {
  local what=$1 log=$CACHE/setup-$2.log; shift 2
  print -r -- $'\n'"$what (log: $log)"
  "$@" 2>&1 | tee $log
  (( pipestatus[1] == 0 ))
}
rm -f $CACHE/ios_build.log
step "Building the app and putting it on the iPhone" app $ROOT/tools/build-app.sh ||
  fail "tools/build-app.sh failed. Its log: $CACHE/setup-app.log, and Xcode's own: $CACHE/ios_build.log"
step "Building the Mac part" mac $ROOT/tools/build-mac.sh || fail "tools/build-mac.sh failed. Its log: $CACHE/setup-mac.log"
step "Installing the service on this Mac" install $CACHE/target/release/freefall install --phone $udid ||
  fail "freefall install failed. Its log: $CACHE/setup-install.log"

# MARK: what is left for him

print "\nDone."
[ $project = free.yml ] && print "With a free account the app runs for seven days. Run tools/setup.sh again after that."
print "\nOn the iPhone:"
[ $project = free.yml ] && print "  Settings, General, VPN & Device Management: trust your developer account."
print "  Open Freefall."
print "  Allow this Mac with your face."
print "  Allow the microphone."
# the time would be told by the phone itself, and show nothing of the way to the Mac
print "  Tap the dial and say “open the Calculator” (in Turkish: “Hesap Makinesi'ni aç”). When it opens, everything works together."
