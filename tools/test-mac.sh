#!/bin/zsh
# All tests of mac/ or engine/, built once and then run four programs at a time, those first that took longest the last time. mac/ takes about three minutes on ten cores.
# usage: test-mac.sh [mac|engine] [cargo arguments]
# Only one full run at a time on a Mac: two of them take twice as long each, and a browser that is left waiting looks like a page on which nothing happens. For the same reason whatever
# failed is run once more, alone, and both results are told. The tests in a browser need Node and Playwright (mac/tests/browser_phone.rs) and do nothing without them.
source ${0:A:h}/env.sh
trap - EXIT INT TERM
part=mac; [[ $1 == (mac|engine) ]] && { part=$1; shift }
# without what only a debugger reads, which was three quarters of 14 GB
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_TARGET_DIR=$CACHE/target-bench NODE_PATH=${NODE_PATH:-$(npm root -g 2>/dev/null)}
# the programs are started below and not by cargo, which would give them this (`mac/.cargo/config.toml`)
export RUST_MIN_STACK=16777216
export PATH="${$(rustup which cargo --toolchain stable):h}:$PATH"
cd $ROOT/$part || exit 1

turn=$CACHE/at-the-tests
# whoever has had it for a quarter of an hour is gone
until mkdir $turn 2>/dev/null; do (( $(date +%s) - $(stat -f %m $turn 2>/dev/null || date +%s) > 900 )) && rmdir $turn 2>/dev/null; sleep 5; done
export out=$(mktemp -d)
trap 'rmdir $turn 2>/dev/null; rm -rf $out' EXIT
trap "exit 130" INT TERM

# cargo takes what another worktree has built last for this one's, if its files are newer
touch src/*.rs tests/*.rs(N)
nice -n 5 cargo test --no-run --message-format=json "$@" 2> $out/build > $out/messages || { grep -E "^error" -A6 $out/build | head -40; exit 1 }
python3 -I -c "
import json, sys
for line in open(sys.argv[1]):
    one = json.loads(line) if line.startswith('{') else {}
    if one.get('reason') == 'compiler-artifact' and one.get('executable') and one['profile']['test']: print(one['executable'])" $out/messages | sort -u > $out/programs
echo "built $(wc -l < $out/programs | tr -d ' ') programs in $SECONDS s"

# copies, because another worktree may build over them meanwhile
mkdir $out/run $out/said; while read program; do cp $program $out/run/; done < $out/programs
print -r -- '#!/bin/sh
# each of these tests has a browser of its own, and ten of them at once leave no room in the memory
case $1 in browser_phone*|numbers*) export RUST_TEST_THREADS=4;; esac
begun=$(date +%s); nice -n 5 "$out/run/$1" > "$out/said/$1" 2>&1 || echo "$1" >> "$out/failed"
echo "$(( $(date +%s) - begun )) ${1%-*}" >> "$out/took"' > $out/one; chmod +x $out/one
took=$CACHE/took-$part.txt; touch $took
{ sort -rn $took | while read seconds name; do ls $out/run | grep "^$name-"; done; ls $out/run } | awk '!seen[$0]++' | xargs -P 4 -n 1 $out/one
mv $out/took $took; echo "longest: $(sort -rn $took | head -4 | awk '{printf "%s %s s, ", $2, $1}')"

code=0; mkdir -p $CACHE/failed-tests
[ -e $out/failed ] && while read name; do
  cp $out/said/$name $CACHE/failed-tests/
  if nice -n 5 $out/run/$name > $out/second 2>&1; then
    echo "${name%-*} passes alone; at a load of $(sysctl -n vm.loadavg | awk '{print $2}') these had failed: $(grep -E '^test .* FAILED' $out/said/$name | awk '{print $2}' | tr '\n' ' ')"
    mv $out/second $out/said/$name
  else
    code=1; echo "FAILED ${name%-*}, all of it in $CACHE/failed-tests/$name"
    grep -E "^test .* FAILED|panicked at|left:|right:|assertion" $out/said/$name | cut -c1-300 | head -12
  fi
done < $out/failed
grep -hE "^test result" $out/said/* | awk '{passed += $4; failed += $6; ignored += $8} END {print passed " passed, " failed " failed, " ignored " ignored"}'
echo "in $SECONDS s"
exit $code
