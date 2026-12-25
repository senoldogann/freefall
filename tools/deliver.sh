#!/bin/zsh
# Puts what was built on phone and Mac, wherever the phone is. usage: deliver.sh [Debug|Release]
# Before: FAR=1 tools/build-app.sh and tools/build-mac.sh. iOS lets a new tunnel in only while the phone is on some Wi-Fi, so
# the service that runs is stopped only after that was tried.
source ${0:A:h}/env.sh
trap - EXIT INT TERM
app=$CACHE/ios/Build/Products/${1:-Debug}-iphoneos/Freefall.app
address=$(python3 -I -c 'import json,os; print(json.load(open(os.path.expanduser("~/Library/Application Support/Freefall/place.json")))["address"])') || exit 1
nc -z -G 5 $address 49152 > /dev/null 2>&1 || { echo "the phone lets no new tunnel in now: it is on mobile data, off or asleep"; exit 1 }
stop_service
trap start_service EXIT
$FREEFALL put --phone $FREEFALL_PHONE $app || exit 1
trap - EXIT
$FREEFALL install --phone $FREEFALL_PHONE
