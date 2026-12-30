#!/bin/zsh
# The app's own tests (`ios/Tests`) in a light simulator, without a phone. They take half a minute, building before them one to three.
# usage: test-app.sh [FreefallScreens]
# FreefallScreens is instead Apple's accessibility audit of every page (`ios/ScreenTests`), which takes about fifteen minutes.
source ${0:A:h}/env.sh
trap - EXIT INT TERM
log=$CACHE/test-app.log
# as on GitHub: quickly built is enough for tests
(build_engine aarch64-apple-ios-sim --config 'profile.release.lto=false' --config 'profile.release.codegen-units=16' --config 'profile.release.opt-level=0') || exit 1
# Only the phone needs the smallest possible tunnel. Keep these settings local to this build.
CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=0 \
  build_route aarch64-apple-ios-sim || exit 1
build_tailnet iphonesimulator || exit 1
cd $ROOT/ios && xcodegen generate --quiet || exit 1
tests=${1:-FreefallTests}
[ $tests = FreefallScreens ] && scheme=Screens || scheme=Freefall
what=(-project Freefall.xcodeproj -scheme $scheme -only-testing:$tests -derivedDataPath $CACHE/sim-dd CODE_SIGNING_ALLOWED=NO FREEFALL_APP=$FREEFALL_APP)
xcodebuild build-for-testing $what -destination "generic/platform=iOS Simulator" ONLY_ACTIVE_ARCH=YES ARCHS=arm64 COMPILER_INDEX_STORE_ENABLE=NO \
  ASSETCATALOG_COMPILER_OPTIMIZATION=time EXCLUDED_SOURCE_FILE_NAMES='Icon-*.icon' > $log 2>&1 ||
  { grep -E "error:" $log | sort -u | head -20; exit 1; }
$ROOT/tools/light-simulator.sh nothing zsh -c 'xcodebuild test-without-building "$@" -destination "platform=iOS Simulator,id=$SIMULATOR"' test $what > $log 2>&1
result=$?
grep -aE "✘|Test run with|^AUDIT|^Test Case" $log | sort -u | cut -c1-240
# without tests that failed it was something else
[ $result = 0 ] || grep -aqE "✘|^AUDIT" $log || tail -20 $log
exit $result
