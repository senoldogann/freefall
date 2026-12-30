#!/bin/zsh
# Builds the app and puts it on the phone. usage: build-app.sh [Debug|Release] [project.yml|side-button.yml|free.yml]
# Without the second one it takes FREEFALL_PROJECT of tools/local.env, and else project.yml.
# With FAR=1 it only builds; `deliver.sh` puts it on a phone that is not in the home network, `by-link.sh` on one that is on mobile
# data. With LIGHT=1 as well only the first icon comes along: the others are most of what has to be downloaded.
source ${0:A:h}/env.sh
trap - EXIT INT TERM
kind=${1:-Debug} log=$CACHE/ios_build.log spec=${2:-${FREEFALL_PROJECT:-project.yml}}
place="platform=iOS,id=$FREEFALL_PHONE" only=()
if [ -n "$FAR" ]; then
  # Xcode leaves out what other models need only when it sees the phone, and every icon brings 5 MB of pictures otherwise
  place=generic/platform=iOS only=("ASSETCATALOG_OTHER_FLAGS=--filter-for-device-model $FREEFALL_MODEL --filter-for-device-os-version 27.0")
fi
if [ -n "$LIGHT" ]; then only+=("EXCLUDED_SOURCE_FILE_NAMES=$(cd $ROOT/ios/App/Icons && echo Icon-*.icon)"); fi
build_engine aarch64-apple-ios || exit 1
# free.yml is the app without the tunnel, so what lives in it is not built, and `go` is not needed
if [ $spec != free.yml ]; then build_route aarch64-apple-ios && build_tailnet iphoneos || exit 1; fi
# iOS takes no app from a link that has the number of the one it installed from there before, and does not say so (2026-12-26)
version=$(date +%y).$((10#$(date +%m%d))).$((10#$(date +%H%M)))
cd $ROOT/ios && xcodegen generate --quiet --spec $spec || exit 1
xcodebuild build -project Freefall.xcodeproj -scheme Freefall -configuration $kind -destination $place \
  -derivedDataPath $CACHE/ios -allowProvisioningUpdates -allowProvisioningDeviceRegistration DEVELOPMENT_TEAM=$FREEFALL_TEAM FREEFALL_APP=$FREEFALL_APP CURRENT_PROJECT_VERSION=$version "${only[@]}" -quiet > $log 2>&1
result=$?
grep -E 'error|warning: ' $log | sort -u | cut -c1-240 | head -24
[ $result = 0 ] || exit $result
[ -n "$FAR" ] && exit 0
# whoever calls this has to hear that the phone did not take it
set -o pipefail
xcrun devicectl device install app --device $FREEFALL_PHONE $CACHE/ios/Build/Products/$kind-iphoneos/Freefall.app 2>&1 | grep -iE 'bundleID|error|failed' | cut -c1-160
