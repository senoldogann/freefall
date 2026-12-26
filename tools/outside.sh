#!/bin/zsh
# Waits until the phone is on mobile data only, then has it hear sentences and prints every step with its time. Needs a debug build of the
# app that is open on the phone, with "Dışarıda" switched on.
# usage: outside.sh "sentence"...
source ${0:A:h}/env.sh
trace=$CACHE/outside.log
address=$(python3 -I -c 'import json,os; print(json.load(open(os.path.expanduser("~/Library/Application Support/Freefall/place.json")))["address"])') || exit 1
# at home iOS opens this door to whoever comes over the private network, and on mobile data it does not
for i in {1..900}; do nc -z -G 2 $address 49152 > /dev/null 2>&1 || { sleep 3; nc -z -G 2 $address 49152 > /dev/null 2>&1 || break; }; sleep 2; done
echo "outside since $(date +%H:%M:%S)"
stop_service
# what is on the screen during a test is in there
trap 'start_service; rm -f $trace' EXIT
: > $trace; (FREEFALL_TRACE=1 $FREEFALL serve --phone $FREEFALL_PHONE > $trace 2>&1 &)
# the app calls only while it is in front, and its owner may be elsewhere
for i in {1..3600}; do sleep 0.5; grep -q "the phone reads itself.*ready=true" $trace && break; done
grep -E "on the line|reads itself|stays out|no way" $trace | cut -c12-140
grep -q "the phone reads itself.*ready=true" $trace || { echo "the phone never said that it reads itself"; exit 1 }
sleep 3; $FREEFALL rehearse silent; is_silent=1; sleep 1.5
for words in "$@"; do
  seen=$(wc -l < $trace)
  $FREEFALL rehearse "$words"
  for i in {1..120}; do sleep 0.5; tail -n +$((seen + 1)) $trace | grep -qE "INFO way|done by itself|failed|hung up" && break; done
  sleep 2; echo "== $words"; tail -n +$((seen + 1)) $trace | grep -E "sentence|page|thought|step|finished|result|way|by itself|ERROR|WARN|hung up|line" | cut -c18-230
done
# where the time went on the phone itself
seen=$(wc -l < $trace); $FREEFALL rehearse diary; sleep 2; tail -n +$((seen + 1)) $trace | grep "tunnel:" | sed 's/.*tunnel: //' | cut -c1-160
