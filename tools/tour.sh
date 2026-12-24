#!/bin/zsh
# Has the phone hear sentences and prints every step with its time. Needs a debug build of the app.
# usage: tour.sh "sentence"...   Call `freefall install` afterwards to have the service back.
source ${0:A:h}/env.sh
trace=$CACHE/trace.log
stop_service
: > $trace; (FREEFALL_TRACE=1 $FREEFALL serve --phone $FREEFALL_PHONE > $trace 2>&1 &)
for i in {1..20}; do sleep 1; grep -q "phone connected" $trace && break; done; sleep 2
seen=$(wc -l < $trace)
for words in "$@"; do
  $FREEFALL rehearse "$words"
  for i in {1..240}; do sleep 0.5; [ $(tail -n +$((seen + 1)) $trace | grep -cE "finished|done by itself") -gt 0 ] && break; done
  sleep 4; echo "== $words"; tail -n +$((seen + 1)) $trace | grep -vE "connected|app gone" | cut -c18-250; seen=$(wc -l < $trace)
done
