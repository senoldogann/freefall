#!/bin/zsh
# Reads the battery of the phone and tells what it used since the last time. usage: power.sh "what was going on since then"
# The service stops for some seconds, because only one program talks to the phone at a time. Everything read so far is in power.tsv.
source ${0:A:h}/env.sh
[ -n "$1" ] || { echo 'usage: power.sh "what was going on since the last time"'; exit 1 }
file=$CACHE/power.tsv
stop_service
now=$($CACHE/target/release/lab $FREEFALL_PHONE power) || exit 1
last=$(tail -1 $file 2>/dev/null)
print -r -- "$(date +%s)\t$now\t$1" >> $file
print -r -- "$last\n$(tail -1 $file)" | awk -F '\t' '
  NR == 1 { split($0, a, "\t"); next }
  { hours = ($1 - a[1]) / 3600; printf "now %d mAh, %d %%, %s\n", $2, $3, $4 ? "on the charger" : "off the charger"
    if (!a[1]) exit
    printf "%.2f h: %d mAh and %d points less, %.0f mAh an hour", hours, a[2] - $2, a[3] - $3, (a[2] - $2) / hours
    if ($6 > a[6]) printf ", %.0f mW in the mean of %d samples", ($5 - a[5]) / ($6 - a[6]), $6 - a[6]
    print ($4 || a[4]) ? " (on the charger at one end: tells nothing)" : "" }'
