#!/bin/zsh
# Puts what was built on phone and Mac, wherever the phone is. usage: deliver.sh [Debug|Release]
# Before: FAR=1 tools/build-app.sh and tools/build-mac.sh. iOS lets a new tunnel in only while the phone is on some Wi-Fi.
source ${0:A:h}/env.sh
app=$CACHE/ios/Build/Products/${1:-Debug}-iphoneos/Freefall.app
# the Mac first: a new one understands the app from before, and if the phone leaves the Wi-Fi in between both still talk to each other.
# Not so an app from before the sealed lines once a sealed one has greeted this Mac: it is refused until a current app is on the phone
$FREEFALL install --phone $FREEFALL_PHONE || exit $?
# started again when this ends, whatever becomes of the app
stop_service
$FREEFALL put --phone $FREEFALL_PHONE $app || exit $?
