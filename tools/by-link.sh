#!/bin/zsh
# Puts what was built on this Mac and gives the phone a page from which it installs the app itself, on whatever network it is.
# usage: by-link.sh [off]
# Before: FAR=1 LIGHT=1 tools/build-app.sh and tools/build-mac.sh. The page is for the owner's own devices only: Tailscale brings
# it to them, with a certificate, and to nobody else. `off` takes it away again.
source ${0:A:h}/env.sh
trap - EXIT INT TERM
tailscale=/Applications/Tailscale.app/Contents/MacOS/Tailscale page=$CACHE/update port=8443
pkill -f "tools/update-page.py" 2>/dev/null
[ "$1" = off ] && { $tailscale serve --https=$port off; exit }
app=$CACHE/ios/Build/Products/Debug-iphoneos/Freefall.app
codesign --verify --deep --strict $app || exit 1
rm -rf $page && mkdir -p $page/files/Payload || exit 1
cp -R $app $page/files/Payload/ && version=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleVersion' $app/Info.plist) && (cd $page/files && zip -qr -9 -X Freefall-$version.ipa Payload) && rm -rf $page/files/Payload || exit 1
name=$($tailscale status --json | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["Self"]["DNSName"].rstrip("."))') || exit 1
mac=$($FREEFALL bell --phone $FREEFALL_PHONE) || exit 1
nohup python3 -I $ROOT/tools/update-page.py $page/files https://$name:$port "$mac" $version $FREEFALL_APP > $page/log 2>&1 &!
$tailscale serve --bg --https=$port http://127.0.0.1:8794 > /dev/null || exit 1
$FREEFALL install --phone $FREEFALL_PHONE || exit 1
echo "https://$name:$port"
