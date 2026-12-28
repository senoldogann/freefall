#!/bin/zsh
# Reads the battery of the phone and tells what it gave since the last time; hours on the charger do not count.
# usage: power.sh "what was going on since the last time"
# The service stops for some seconds, because only one program talks to the phone at a time. Every reading so far is in power.tsv.
source ${0:A:h}/env.sh
[ -n "$1" ] || { echo 'usage: power.sh "what was going on since the last time"'; exit 1 }
file=$CACHE/power.tsv
stop_service
now=$($CACHE/target/release/lab $FREEFALL_PHONE power) || exit 1
last=$(tail -1 $file 2>/dev/null)
printf '%s\t%s\t%s\n' $(date +%s) "$now" "$1" >> $file
{ print -r -- "$last"; tail -1 $file } | awk -F '\t' '
  NR == 1 { split($0, a, "\t"); next }
  { printf "now %d %%, %s\n", $2, $3 ? "on the charger" : "off the charger" }
  a[1] && $5 > a[5] { printf "%.2f h passed, %.2f h of them on battery: %.0f mW in the mean, %d points less\n", ($1 - a[1]) / 3600, ($5 - a[5]) / 3600, ($4 - a[4]) / ($5 - a[5]), a[2] - $2 }
  a[1] && $5 < a[5] { print "the phone was started anew since the last reading: nothing to compare" }'
