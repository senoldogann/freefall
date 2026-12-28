#!/bin/zsh
# Has the agent inside the app do requests, while the Mac stays out of the phone and does not think: only a made-up model answers. Needs a debug
# build of the app that is open on the phone, with "Dışarıda" switched on. Times and memory are printed, no words from the screen.
# usage: here.sh "sentence|answer of the model|next answer"...   (" // " begins a new line in an answer)
source ${0:A:h}/env.sh
trace=$CACHE/here.log
stop_service
trap 'start_service; rm -f $trace' EXIT
: > $trace; (FREEFALL_STAY_OUT=1 $FREEFALL serve --phone $FREEFALL_PHONE > $trace 2>&1 &)
for i in {1..80}; do sleep 0.5; grep -q "the phone reads itself.*ready=true" $trace && break; done
grep -q "the phone reads itself.*ready=true" $trace || { echo "the phone never said that it reads itself"; tail -3 $trace | cut -c12-150; exit 1 }
sleep 1; $FREEFALL rehearse silent; is_silent=1; sleep 1
for words in "$@"; do
  seen=$(wc -l < $trace); $FREEFALL rehearse "here:$words"
  for i in {1..240}; do sleep 0.25; tail -n +$((seen + 1)) $trace | grep -q "here: over" && break; done
  echo "== ${words%%|*}"; tail -n +$((seen + 1)) $trace | grep -oE 'here: [^"]+|does not [^"]+' 
done
