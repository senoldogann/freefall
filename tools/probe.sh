#!/bin/zsh
# The trial of whether the phone lets itself in and keeps the way outside (ios/probe.yml, freefall probe). Builds both sides, offers the
# app to the owner's own devices on a page in his private network, and waits for what it finds out. Freefall itself goes on meanwhile.
# usage: probe.sh build | probe.sh offer
source ${0:A:h}/env.sh
trap - EXIT INT TERM
export CARGO_TARGET_DIR=$CACHE/target-probe
tailscale=/Applications/Tailscale.app/Contents/MacOS/Tailscale page=$CACHE/probe-page port=8794
app=$CACHE/dd-probe-signed/Build/Products/Release-iphoneos/Probe.app
case $1 in
build)
  (cd $ROOT/route && PATH=~/.cargo/bin:$PATH IPHONEOS_DEPLOYMENT_TARGET=27.0 CARGO_TARGET_DIR=$CACHE/target-route cargo +stable build --quiet --release --target aarch64-apple-ios) || exit 1
  (cd $ROOT/mac && cargo build --release --quiet --bin freefall) || exit 1
  identity=$(security find-identity -v -p codesigning | awk -F'"' '/Apple Development/ {print $2; exit}')
  codesign --force --options runtime --identifier dev.freefall.freefall --sign "$identity" $CARGO_TARGET_DIR/release/freefall || exit 1
  cd $ROOT/ios && xcodegen generate --quiet --spec probe.yml || exit 1
  xcodebuild build -project Probe.xcodeproj -scheme Probe -configuration Release -destination generic/platform=iOS -derivedDataPath $CACHE/dd-probe-signed \
    -allowProvisioningUpdates DEVELOPMENT_TEAM=$FREEFALL_TEAM FREEFALL_MAC=$($tailscale ip -4) -quiet > $CACHE/probe_build.log 2>&1 || { grep -E "error" $CACHE/probe_build.log | sort -u | cut -c1-300 | head; exit 1 }
  codesign --verify --deep --strict $app
  ;;
offer)
  address=$($tailscale serve status | awk -v port=$port '/^https/ {url=$1} $0 ~ "127.0.0.1:" port "$" {print url; exit}')
  [ -n "$address" ] || { echo "no page of this private network leads to 127.0.0.1:$port"; exit 1 }
  rm -rf $page && mkdir -p $page/Payload && cp -R $app $page/Payload/ && (cd $page && zip -qr -9 -X Probe.ipa Payload && rm -rf Payload) || exit 1
  python3 -I $ROOT/tools/probe-page.py $page "$address" || exit 1
  python3 -m http.server $port --bind 127.0.0.1 --directory $page > /dev/null 2>&1 &
  trap "kill $!" EXIT INT TERM
  echo "$address/"
  $CARGO_TARGET_DIR/release/freefall probe --phone $FREEFALL_PHONE
  ;;
*) echo "usage: probe.sh build | probe.sh offer"; exit 1 ;;
esac
