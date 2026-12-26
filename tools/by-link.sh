#!/bin/zsh
# Installs the newly built Mac service (with authenticated WSS Funnel + tokenized OTA serving on 127.0.0.1:8794),
# stages Freefall.ipa + signed Freefall5G.shortcut under a 128-bit random token, enables Tailscale Funnel on :8443,
# and prints the tokenized OTA install URL (works on 5G even with Tailscale VPN off).
# usage: by-link.sh [off]
source ${0:A:h}/env.sh
trap - EXIT INT TERM
tailscale=/Applications/Tailscale.app/Contents/MacOS/Tailscale page=$CACHE/update port=8443
pkill -f "tools/update-page.py" 2>/dev/null
if [ "$1" = off ]; then
  rm -f $page/token
  exit 0
fi
app=$CACHE/ios/Build/Products/Debug-iphoneos/Freefall.app
codesign --verify --deep --strict $app || exit 1
rm -rf $page && mkdir -p $page/files/Payload || exit 1
cp -R $app $page/files/Payload/ && (cd $page/files && zip -qr -9 -X Freefall.ipa Payload) && rm -rf $page/files/Payload || exit 1
python3 -I $ROOT/tools/make-shortcut.py $page/files/Freefall5G.shortcut || exit 1
token=$(python3 -I -c 'import secrets; print(secrets.token_hex(16))') || exit 1
printf '%s' "$token" > $page/token && chmod 600 $page/token
name=$($tailscale status --json | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["Self"]["DNSName"].rstrip("."))') || exit 1
url="https://$name:$port/u/$token"
python3 -I $ROOT/tools/update-page.py $page/files "$url" || exit 1
$FREEFALL install --phone $FREEFALL_PHONE || exit 1
$tailscale funnel --bg --https=$port http://127.0.0.1:8794 > /dev/null || exit 1
echo "$url/"
