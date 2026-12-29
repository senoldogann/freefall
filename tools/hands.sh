#!/bin/zsh
# Measures on the phone what the simulated one cannot tell about pressing, writing and waiting, and whether the frame around what is pressed is seen, goes
# away and lets fingers through (mac/src/bin/lab/hands.rs, research_notes/2026-12-29-faster-hands.md). One table: as it is done now, and as it could be.
# Takes two to three minutes in Ayarlar only, on an unlocked phone that nobody touches meanwhile. Needs tools/build-mac.sh. usage: hands.sh [row...]
source ${0:A:h}/env.sh
lab=($CACHE/target/release/lab $FREEFALL_PHONE)
rows=(mark press motion still return keyboard write)
[ $# -gt 0 ] && rows=($@)
out=$(mktemp)
# whatever ends this, the phone moves as before, Ayarlar is left alone and the service is back
restore() {
  trap '' INT TERM
  [ -n "$running" ] && kill $running 2>/dev/null && wait $running 2>/dev/null
  if [ -n "$motion" ]; then
    now=$($lab "motion:$motion" motion 2>&1 | tail -1)
    [ "$now" = "motion: $motion" ] || echo "REDUCE MOTION WAS $motion AND MAY BE ANOTHER NOW: Ayarlar, Erişilebilirlik, Hareket ($now)"
  fi
  rm -f $out
  start_service
}
trap restore EXIT
stop_service
# the phone still holds the reader of the service for some seconds, and another one gets no answer until then
sleep 6
was=$($lab motion 2>&1 | tail -1)
case $was in
  "motion: on"|"motion: off") motion=${was#motion: } ;;
  *) echo "the phone is not there: $was"; exit 1 ;;
esac
$lab hands:${^rows} > $out 2>&1 &
running=$!
# a row that hangs must not keep the owner's service away
for i in {1..170}; do kill -0 $running 2>/dev/null || break; sleep 1; done
kill $running 2>/dev/null && echo "stopped after 170 s, so the last rows are missing"
wait $running 2>/dev/null; running=
awk -F '\t' '
  BEGIN { printf "%-70s %8s %8s  %s\n", "ms, the median", "now", "could be", "" }
  /^hands:/ && NF >= 3 { sub(/^hands:[a-z]+: /, "", $1); printf "%-70s %8s %8s  %s\n", $1, $2, $3, $4; next }
  /^hands:|^Error/ { print }' $out
