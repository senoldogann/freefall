#!/bin/zsh
# Builds the app and puts it on the phone. usage: build-app.sh [Debug|Release] [project.yml|side-button.yml]
source ${0:A:h}/env.sh
trap - EXIT INT TERM
kind=${1:-Debug} log=$CACHE/ios_build.log
build_voice --release --lib --target aarch64-apple-ios || exit 1
cd $ROOT/ios && xcodegen generate --quiet --spec ${2:-project.yml} || exit 1
xcodebuild build -project Freefall.xcodeproj -scheme Freefall -configuration $kind -destination "platform=iOS,id=$FREEFALL_PHONE" \
  -derivedDataPath $CACHE/ios -allowProvisioningUpdates DEVELOPMENT_TEAM=$FREEFALL_TEAM -quiet > $log 2>&1
result=$?
grep -E 'error|warning: ' $log | sort -u | cut -c1-240 | head -24
[ $result = 0 ] || exit $result
xcrun devicectl device install app --device $FREEFALL_PHONE $CACHE/ios/Build/Products/$kind-iphoneos/Freefall.app 2>&1 | grep -iE 'bundleID|error|failed' | cut -c1-160
