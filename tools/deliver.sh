#!/bin/zsh
# Puts what was built on phone and Mac, wherever the phone is. usage: deliver.sh [Debug|Release]
# Before: FAR=1 tools/build-app.sh and tools/build-mac.sh. iOS lets a new tunnel in only while the phone is on some Wi-Fi.
source ${0:A:h}/env.sh
app=$CACHE/ios/Build/Products/${1:-Debug}-iphoneos/Freefall.app
stop_service
$FREEFALL put --phone $FREEFALL_PHONE $app || exit $?
$FREEFALL install --phone $FREEFALL_PHONE || exit $?
trap - EXIT
