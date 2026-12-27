#!/bin/zsh
# The app's own tests (`ios/Tests`) in a light simulator, without a phone. They take half a minute, building before them one to three.
source ${0:A:h}/env.sh
trap - EXIT INT TERM
log=$CACHE/test-app.log
# as on GitHub: quickly built is enough for tests
(cd $ROOT/voice && PATH=~/.cargo/bin:$PATH IPHONEOS_DEPLOYMENT_TARGET=27.0 CARGO_TARGET_DIR=$CACHE/target-voice \
  cargo +stable build --quiet --release --lib --target aarch64-apple-ios-sim --config 'profile.release.lto=false' --config 'profile.release.codegen-units=16' --config 'profile.release.opt-level=0') || exit 1
build_route aarch64-apple-ios-sim && build_tailnet iphonesimulator || exit 1
cd $ROOT/ios && xcodegen generate --quiet || exit 1
what=(-project Freefall.xcodeproj -scheme Freefall -only-testing:FreefallTests -derivedDataPath $CACHE/sim-dd CODE_SIGNING_ALLOWED=NO)
xcodebuild build-for-testing $what -destination "generic/platform=iOS Simulator" ONLY_ACTIVE_ARCH=YES ARCHS=arm64 COMPILER_INDEX_STORE_ENABLE=NO > $log 2>&1 ||
  { grep -E "error:" $log | sort -u | head -20; exit 1; }
$ROOT/tools/light-simulator.sh nothing zsh -c 'xcodebuild test-without-building "$@" -destination "platform=iOS Simulator,id=$SIMULATOR"' test $what > $log 2>&1
result=$?
grep -aE "✘|Test run with" $log | sort -u | cut -c1-240 | head -30
# without tests that failed it was something else
[ $result = 0 ] || grep -aqE "✘" $log || tail -20 $log
exit $result
