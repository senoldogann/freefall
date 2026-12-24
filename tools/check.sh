#!/bin/zsh
# Says sentences to the phone and checks where each one ends. Needs a debug build of the app.
# usage: check.sh "sentence|text the last page or the answer must contain|most thoughts allowed"...
# Call `freefall install` afterwards to have the service back.
source ${0:A:h}/env.sh
export LC_ALL=en_US.UTF-8
trace=$CACHE/trace.log
stop_service
: > $trace; (FREEFALL_TRACE=1 $FREEFALL serve --phone $FREEFALL_PHONE > $trace 2>&1 &)
for i in {1..40}; do sleep 0.5; grep -q "phone connected" $trace && break; done; sleep 1.5
passed=0
for case in "$@"; do
  words=${case%%|*} rest=${case#*|}; wanted=${rest%%|*} most=${rest##*|}
  seen=$(wc -l < $trace)
  $FREEFALL rehearse "$words"
  for i in {1..240}; do sleep 0.25; new=$(tail -n +$((seen + 1)) $trace); echo "$new" | grep -aqE "INFO way|done by itself|task broke off|claude failed" && break; done
  thoughts=$(echo "$new" | grep -aoE "thoughts=[0-9]+" | cut -d= -f2) ms=$(echo "$new" | grep -aoE "finished ms=[0-9]+" | cut -d= -f2)
  verdict=ok
  echo "$new" | grep -a "INFO result" | grep -aqiE "$wanted" || verdict="WRONG PLACE: $(echo "$new" | grep -a "INFO result" | cut -c40-260)"
  [ "${thoughts:-99}" -le "$most" ] || verdict="$verdict, THOUGHT ${thoughts:-?} TIMES"
  [ "$verdict" = ok ] && passed=$((passed + 1))
  printf "%-52s %6s ms  %s thoughts  %s\n" "$words" "${ms:-?}" "${thoughts:-?}" "$verdict"
  # the lesson comes a moment after the task
  for i in {1..16}; do tail -n +$((seen + 1)) $trace | grep -aqE "habit learned|nothing to learn|habit=true" && break; sleep 0.25; done; sleep 1.2
done
echo "$passed of $# right"
