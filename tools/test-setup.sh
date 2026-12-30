#!/bin/zsh
# Tries `setup.sh` in copies of the repository, with made-up programs in front of PATH. Needs no Mac and no phone.
# usage: tools/test-setup.sh
ROOT=${0:A:h:h}
ZSH=${commands[zsh]}
# one folder for each case; they stay in the temporary folder, which the system empties
all_cases=$(mktemp -d) || exit 1
case_number=0 failed=0 tried=0

# usage: program <name> <<'END' (its script)
program() { { print -r -- "#!$ZSH -f"; cat } > $bin/$1; chmod +x $bin/$1 }
# A program that this Mac does not have.
without() { local name; for name in "$@"; do rm -f -- ${bin:?}/$name; done }

# A Mac with everything on it, a copy of the repository and nothing set up yet.
fresh() {
  top=$all_cases/$(( ++case_number ))
  bin=$top/bin home=$top/home repo=$top/repo calls=$top/calls
  mkdir -p $bin $home $repo/tools
  cp $ROOT/tools/{setup.sh,setup-read.py,env.sh} $repo/tools/
  : > $calls
  ln -s ${commands[python3]} $bin/python3
  program uname <<'END'
print arm64
END
  program xcodebuild <<'END'
case $1 in
  -version) print "Xcode 27.2\nBuild version 27C1" ;;
  -checkFirstLaunchStatus) ;;
  *) print -r -- "xcodebuild $*" >> $CALLS ;;
esac
END
  program xcrun <<'END'
case "$1 $2" in
  "devicectl list") cp $TOP/devices.json ${@[-1]} ;;
  "metal --version") [ ! -e $TOP/no-metal ] ;;
  "--sdk "*) print /sdk ;;
  "devicectl device") print bundleID ;;
esac
END
  program defaults <<'END'
cat $TOP/xcode.plist
END
  program brew <<'END'
print -r -- "brew $*" >> $CALLS
END
  program rustup <<'END'
case "$1 $2" in
  "toolchain list") print "stable-aarch64-apple-darwin (active, default)" ;;
  "target list") [ -e $TOP/no-target ] || print aarch64-apple-ios ;;
  *) print -r -- "rustup $*" >> $CALLS ;;
esac
END
  for tool in xcodegen go; do program $tool <<'END'
END
  done
  cat > $repo/tools/build-app.sh <<'END'
#!/bin/zsh
print build-app >> $CALLS
[ ! -e $TOP/broken ] || { print "error: made-up trouble"; exit 1 }
END
  cat > $repo/tools/build-mac.sh <<'END'
#!/bin/zsh
print build-mac >> $CALLS
release=$HOME/Library/Caches/freefall/target/release
mkdir -p $release
print -r -- '#!/bin/sh
echo "freefall $*" >> "$CALLS"' > $release/freefall
chmod +x $release/freefall
END
  chmod +x $repo/tools/*.sh
  devices "$(phone)"
  teams "$(team AB12CD34EF false)"
}

# usage: phone [name=value]... with udid, name, version, transport, state, pairing, mode, fidelity
phone() {
  local udid=00008150-000A1B2C3D4E5F60 name="A phone" version=27.2 transport=wired state=disconnected pairing=paired mode=enabled fidelity=physical
  local pair; for pair in "$@"; do typeset "${pair%%=*}=${pair#*=}"; done
  local way="\"pairingState\": \"$pairing\", \"state\": \"$state\""
  [ -n "$transport" ] && way+=", \"transportType\": \"$transport\""
  print -r -- "{\"identifier\": \"x\", \"properties\": {\"connection\": {$way},
    \"hardware\": {\"productFamily\": \"iPhone\", \"osPlatform\": \"iOS\", \"fidelity\": \"$fidelity\", \"productType\": \"iPhone18,2\", \"marketingName\": \"iPhone 17 Pro Max\", \"udid\": \"$udid\"},
    \"software\": {\"osVersionNumber\": {\"components\": [${version//./, }, 0], \"stringValue\": \"$version\"}},
    \"state\": {\"name\": \"$name\", \"developerModeStatus\": {\"$mode\": {}}}}}"
}
# A simulator and a phone that is not here are in the list of a real Mac, too.
devices() {
  local listed=("$@" "$(phone fidelity=simulated udid=AAAA transport=sameMachine)" "$(phone udid=BBBB state=unavailable transport= name=Gone version=26.0)")
  print -r -- "{\"result\": {\"devices\": [${(j:,:)listed}]}}" > $top/devices.json
}
team() { print -r -- "<dict><key>teamID</key><string>$1</string><key>teamName</key><string>Team $1</string><key>isFreeProvisioningTeam</key><$2/></dict>" }
teams() {
  print -r -- "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>IDEProvisioningTeamByIdentifier</key><dict><key>account</key><array>${(j::)@}</array></dict></dict></plist>" > $top/xcode.plist
}

run() { env -i HOME=$home TOP=$top CALLS=$calls PATH=$bin:/usr/bin:/bin $ZSH -f "$@" 2>&1 }
# usage: setup <what he types> ; leaves what was said in $said and the result in $code
setup() { said=$(print -rn -- "$1" | run $repo/tools/setup.sh); code=$? }
# usage: check <name> <command that succeeds if all is well>...
check() {
  local name=$1; shift
  (( tried++ ))
  if ! "$@"; then (( failed++ )); print -r -- "✘ $name"; print -r -- "$said" | sed 's/^/    /'; fi
}
says() { [[ $said == *"$1"* ]] }
called() { [[ "$(<$calls)" == "$1" ]] }
kept() { [[ "$(cat $repo/tools/local.env 2>/dev/null)" == "$1" ]] }
ended() { (( code == $1 )) }
untouched() { [ ! -e $repo/tools/local.env ] && [ ! -s $calls ] }

paid=$'FREEFALL_PHONE=00008150-000A1B2C3D4E5F60\nFREEFALL_MODEL=iPhone18,2\nFREEFALL_TEAM=AB12CD34EF\nFREEFALL_APP=app.freefall.ab12cd34ef'
built=$'build-app\nbuild-mac\nfreefall install --phone 00008150-000A1B2C3D4E5F60'

fresh; setup ''
check "one phone and one paid team: ends well" ended 0
check "one phone and one paid team: written" kept "$paid"
check "one phone and one paid team: built and installed in order" called "$built"
check "one phone and one paid team: the phone is named" says "iPhone: A phone (iPhone 17 Pro Max)"
check "one phone and one paid team: what is left" says "Allow this Mac with your face."
check "one phone and one paid team: nothing about seven days" eval '! says "seven days"'
: > $calls; setup ''
check "a second time: ends well" ended 0
check "a second time: nothing added" kept "$paid"
check "a second time: built and installed anew" called "$built"
# over Wi-Fi is enough for a phone that was set up before
devices "$(phone transport=localNetwork)"; setup ''
check "a second time over Wi-Fi: ends well" ended 0

fresh; teams "$(team FR33TEAM00 true)"; without go; setup ''
check "a free team: ends well without go" ended 0
check "a free team: the app without the tunnel" kept $'FREEFALL_PHONE=00008150-000A1B2C3D4E5F60\nFREEFALL_MODEL=iPhone18,2\nFREEFALL_TEAM=FR33TEAM00\nFREEFALL_APP=app.freefall.fr33team00\nFREEFALL_PROJECT=free.yml'
check "a free team: seven days are told" says "seven days"
check "a free team: the developer has to be trusted" says "VPN & Device Management"

fresh
devices "$(phone)" "$(phone udid=00008150-FFFF name=Second)"
teams "$(team FR33TEAM00 true)" "$(team AB12CD34EF false)"
setup $'7\n2\n2\n'
check "two phones and two teams: ends well" ended 0
check "two phones and two teams: paid first" says "1) Team AB12CD34EF (AB12CD34EF, paid account)"
check "two phones and two teams: the second of each" kept $'FREEFALL_PHONE=00008150-FFFF\nFREEFALL_MODEL=iPhone18,2\nFREEFALL_TEAM=FR33TEAM00\nFREEFALL_APP=app.freefall.fr33team00\nFREEFALL_PROJECT=free.yml'
fresh; devices "$(phone)" "$(phone udid=00008150-FFFF name=Second)"; setup ''
check "two phones and no answer: stops" ended 1
check "two phones and no answer: nothing done" untouched

# usage: refused <case> <what is said>
refused() {
  check "$1: stops" ended 1
  check "$1: says why" says "$2"
  check "$1: nothing written, nothing built" untouched
}
fresh; print '{"result": {"devices": []}}' > $top/devices.json; setup ''; refused "no phone" "No iPhone was found. Connect it with a cable"
fresh; devices; setup ''; refused "a phone that is not here" "Gone (iPhone 17 Pro Max): connect it to this Mac with a cable"
fresh; devices "$(phone transport=localNetwork)"; setup ''; refused "no cable the first time" "A phone (iPhone 17 Pro Max): connect it to this Mac with a cable"
fresh; devices "$(phone udid=CCCC state=unavailable transport= name=Away)" "$(phone transport=localNetwork)"; setup ''; refused "one phone away, one on Wi-Fi" "A phone (iPhone 17 Pro Max): connect it to this Mac with a cable"
fresh; devices "$(phone pairing=unpaired)"; setup ''; refused "not trusted" "tap Trust"
fresh; devices "$(phone mode=disabled)"; setup ''; refused "no Developer Mode" "A phone (iPhone 17 Pro Max): turn on Developer Mode"
fresh; devices "$(phone version=27.1)"; setup ''; refused "iOS too old" "update it to iOS 27.2 or later, it has 27.1"
fresh; teams; setup ''; refused "no team" "Xcode, Settings, Accounts"
fresh; program uname <<'END'
print x86_64
END
setup ''; refused "an Intel Mac" "Apple silicon"
fresh; program xcodebuild <<'END'
print "Xcode 27.1"
END
setup ''; refused "an old Xcode" "27.2 or later is needed"

fresh
old=$'# mine\nFREEFALL_TEAM=AB12CD34EF\nMY_OWN_LINE="kept as it is"'
# without a new line at its end
print -rn -- "$old" > $repo/tools/local.env
setup ''
check "an old file: ends well" ended 0
check "an old file: completed, without FREEFALL_APP" kept "$old"$'\nFREEFALL_PHONE=00008150-000A1B2C3D4E5F60\nFREEFALL_MODEL=iPhone18,2'
check "an old file: the identifier it has is told" says "dev.freefall.app"

fresh; without xcodegen; touch $top/no-metal $top/no-target; setup $'y\n'
check "missing tools and a yes: ends well" ended 0
check "missing tools and a yes: installed, then built" called $'brew install xcodegen\nrustup target add aarch64-apple-ios --toolchain stable\nxcodebuild -downloadComponent MetalToolchain\n'"$built"
fresh; without xcodegen; setup $'n\n'
check "a missing tool and a no: stops" ended 1
check "a missing tool and a no: names it and the command" says "brew install xcodegen"
check "a missing tool and a no: nothing done" untouched
fresh; without rustup go brew; setup $'y\n'
check "no rustup and no Homebrew: stops" ended 1
check "no rustup: where it is had" says "https://rustup.rs"
check "no Homebrew: where it is had" says "https://brew.sh"
check "no rustup: nothing done" untouched

fresh; touch $top/broken; setup ''
check "a build that fails: stops" ended 1
check "a build that fails: says which and where its log is" says "tools/build-app.sh failed. Its log: $home/Library/Caches/freefall/setup-app.log"
check "a build that fails: nothing after it" called "build-app"
check "a build that fails: the log holds what was said" grep -q "made-up trouble" $home/Library/Caches/freefall/setup-app.log

# the real build-app.sh: what an app without the tunnel leaves out. usage: builds <line of local.env>
builds() {
  fresh
  cp $ROOT/tools/build-app.sh $repo/tools/build-app.sh
  mkdir -p $repo/{engine,route,tailnet,ios} $home/Library/Caches/freefall
  print -r -- "FREEFALL_PHONE=x"$'\n'"$1" > $repo/tools/local.env
  for tool in cargo xcodegen go; do program $tool <<'END'
print -r -- "${0:t} ${PWD:t} $*" >> $CALLS
END
  done
  said=$(run $repo/tools/build-app.sh); code=$?
}
has() { grep -q -- "$1" $calls }
builds "FREEFALL_PROJECT=free.yml"
check "a free build: ends well" ended 0
check "a free build: the engine and free.yml" eval 'has "cargo engine" && has "xcodegen ios generate --quiet --spec free.yml"'
check "a free build: neither route nor tailnet" eval '! has "cargo route" && ! has "go tailnet"'
builds ""
check "a full build: ends well" ended 0
check "a full build: route, tailnet and project.yml" eval 'has "cargo route" && has "go tailnet" && has "--spec project.yml"'

print "$tried checks, $failed failed (the cases are in $all_cases)"
(( ! failed ))
