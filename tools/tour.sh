#!/bin/zsh
# Has the phone hear sentences and prints every step with its time. Needs a debug build of the app.
# usage: tour.sh "sentence"...
source ${0:A:h}/env.sh
trace=$CACHE/trace.log
stop_service
: > $trace; (FREEFALL_TRACE=1 $FREEFALL serve --phone $FREEFALL_PHONE > $trace 2>&1 &)
for i in {1..20}; do sleep 1; grep -q "phone connected" $trace && break; done; sleep 2; be_quiet
seen=$(wc -l < $trace)
for words in "$@"; do
  $FREEFALL rehearse "$words"
  # a job of several parts can take minutes, and each of them finishes for itself
  for i in {1..1200}; do
    sleep 0.5; new=$(tail -n +$((seen + 1)) $trace)
    if echo "$new" | grep -q "a job parts="; then echo "$new" | grep -q "a job is over" && break
    else echo "$new" | grep -qE "finished|done by itself" && sleep 0.5 && ! tail -n +$((seen + 1)) $trace | grep -q "a job parts=" && break; [ $i -gt 240 ] && break; fi
  done
  sleep 4; echo "== $words"; tail -n +$((seen + 1)) $trace | grep -vE "connected|app gone" | cut -c18-250; seen=$(wc -l < $trace)
done
