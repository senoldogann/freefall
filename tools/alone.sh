#!/bin/zsh
# Has the phone do sentences by itself through its own tunnel, as on mobile data, while it is at home: the Mac only thinks. Prints every
# step with its time, and what took long on the phone itself. Needs a debug build of the app that is open on the phone.
# usage: alone.sh "sentence"...
source ${0:A:h}/env.sh
trace=$CACHE/alone.log
stop_service
# what is on the screen during a test is in there
trap 'start_service; rm -f $trace' EXIT
: > $trace; (FREEFALL_STAY_OUT=1 FREEFALL_TRACE=1 $FREEFALL serve --phone $FREEFALL_PHONE > $trace 2>&1 &)
for i in {1..80}; do sleep 0.5; grep -q "the phone reads itself.*ready=true" $trace && break; done
grep -q "the phone reads itself.*ready=true" $trace || { echo "the phone never said that it reads itself"; tail -3 $trace | cut -c12-150; exit 1 }
sleep 1; $FREEFALL rehearse silent; is_silent=1; sleep 1; $FREEFALL rehearse diary; sleep 1
for words in "$@"; do
  seen=$(wc -l < $trace); $FREEFALL rehearse "$words"
  for i in {1..240}; do sleep 0.25; tail -n +$((seen + 1)) $trace | grep -qE "INFO way|done by itself|broke off|hung up" && break; done
  sleep 1; $FREEFALL rehearse diary; sleep 1
  echo "== $words: $(tail -n +$((seen + 1)) $trace | grep -aoE 'finished ms=[0-9]+|end="[a-z ]+"|thoughts=[0-9]+' | tr '\n' ' ')"
  tail -n +$((seen + 1)) $trace | grep -E "step|thought|tunnel:|WARN" | sed -E 's/.*(INFO|WARN) //; s/app note text="tunnel: [0-9:.]+/   on the phone:/' | cut -c1-150
done
