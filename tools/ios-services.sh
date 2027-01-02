#!/bin/bash
# ios-services.sh — the "bad paths" of iOS, probed from this Mac.
# Part A: Apple's own web services (work without a phone). Part B: the phone's
# hidden services over the tunnel (skipped gracefully while the phone is away).
# Every path below was tried live on 2026-12-28; the dead ones are kept as probes
# so a change on Apple's side shows up as a different code.
# Usage: tools/ios-services.sh [web|phone|all]
set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
source "$ROOT/tools/local.env" 2>/dev/null || true
PHONE_UDID=${FREEFALL_PHONE:-}
PART=${1:-all}
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT

hit() { # hit NAME URL [curl-args...]
  local name=$1 url=$2; shift 2
  local out
  out=$(curl -sS -m 12 -o "$TMP/body" -w '%{http_code}' "$@" "$url" 2>"$TMP/err")
  local head; head=$(head -c 130 "$TMP/body" 2>/dev/null | tr '\n' ' ' | tr -d '\t')
  printf '%-28s %s  %s\n' "$name" "${out:-ERR}" "$head"
  [ -s "$TMP/err" ] && printf '%-28s ERR %s\n' "" "$(head -c 90 "$TMP/err" | tr '\n' ' ')"
  return 0
}

echo "== A. Apple's web services (no phone needed) =="
# 1. TSS / SHSH: which build Apple still signs for this phone (F8).
#    The old /TSS/ws/v3/ is 404 since the move; the live door is /TSS/controller.
cat > "$TMP/tss.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>apple-model</key><string>iPhone18,2</string>
  <key>cpid</key><data></data>
  <key>sepuid</key><data></data>
</dict></plist>
EOF
hit "TSS controller (live)" "https://gs.apple.com/TSS/controller?action=2" -X POST -H 'Content-Type: text/xml' --data-binary @"$TMP/tss.plist"
hit "TSS ws/v3 (old, dead)" "https://gs.apple.com/TSS/ws/v3/" -X POST -H 'Content-Type: text/xml' --data-binary @"$TMP/tss.plist"
# 2. mesu.apple.com: the manifest of every build Apple still signs, no auth.
hit "mesu SWUpdate xml" "https://mesu.apple.com/assets/com_apple_MobileAsset_SoftwareUpdate/com_apple_MobileAsset_SoftwareUpdate.xml"
# 3. Pallas (gdmf): asset service without Xcode and without a login. JSON, not plist.
#    Build 24C64 = the iOS 27.3 simulator runtime; any MobileAsset build works.
hit "Pallas /v2/assets" "https://gdmf.apple.com/v2/assets" -X POST -H 'Content-Type: application/json' -H 'User-Agent: freefall/1 (+mobileasset)' \
  -d '{"ClientVersion":2,"AssetType":"com.apple.MobileAsset.iOSSimulatorRuntime","AssetAudience":"02d8e57e-dd1c-4090-aa50-b4ed2aef0062","RequestedBuild":"24C64"}'
hit "Pallas /v2/pbm (old)" "https://gdmf.apple.com/v2/pbm" -X POST -H 'Content-Type: application/json' -d '{}'
# 4. The simulator runtime index: 451 downloadables, the build numbers for Pallas.
hit "sim runtime index" "https://devimages-cdn.apple.com/downloads/xcode/simulators/index2.dvtdownloadableindex"
# 5. DeviceCheck: the new host (api.di.mobile.me.apple.com is NXDOMAIN now).
hit "DeviceCheck public_key" "https://api.devicecheck.apple.com/v1/public_key"
hit "DeviceCheck validate" "https://api.devicecheck.apple.com/v1/validate_device_token" -X POST -H 'Content-Type: application/json' -d '{"device_token":"x"}'
# 6. WeatherKit REST: the on-device daemon (S3, error 2) bypassed with a server JWT.
#    availability answers 401 MISSING_AUTH; the data path 302s to the marketing page
#    until the ES256 token is real (WeatherKit key + Service ID in the portal).
JWT="eyJhbGciOiJFUzI1NiIsImtpZCI6IkFBQUFBQUFBQUEiLCJpZCI6IjdEWlo0QUFBREVXLmNvbS5mcmVlZmFsbCJ9.eyJpc3MiOiI3OURaNEFBQTREVyIsImlhdCI6MTczMjY5NDQwMCwiZXhwIjoxNzY0MjU5MjAwLCJzdWIiOiJjb20uZnJlZWZhbGwifQ.c2lnbmF0dXJl"
hit "WeatherKit availability" "https://weatherkit.apple.com/api/v1/availability/65.0121/25.4639?country=FI" -H "Authorization: Bearer $JWT" -H 'Accept: application/json'
hit "WeatherKit data" "https://weatherkit.apple.com/api/data/v1/weather/65.0121/25.4639?language=tr-TR&country=FI" -H "Authorization: Bearer $JWT" -H 'Accept: application/json'
# 7. APNs: TLS + ALPN of the push service (silent push = wake without a tunnel).
apns=$(echo Q | openssl s_client -connect api.push.apple.com:2197 -alpn h2 -servername api.push.apple.com 2>/dev/null | grep -E 'subject=|ALPN protocol' | tr '\n' ' ' | tr -s ' ')
printf '%-28s %s\n' "APNs :2197 TLS" "${apns:-handshake failed}"
# 8. App Store's hidden JSON API: amp-api answers 401 without a web token;
#    the public lookup and search stay open and answer in one call.
hit "amp-api app (tr)" "https://amp-api.apps.apple.com/v1/catalog/tr/apps/389801252?platform=web" -H 'Origin: https://www.apple.com' -H 'User-Agent: Mozilla/5.0'
hit "itunes lookup (tr)" "https://itunes.apple.com/lookup?id=389801252&country=tr"
hit "itunes search (tr)" "https://itunes.apple.com/search?term=kulakl%C4%B1k&country=tr&media=software&limit=1"
# 9. Receipt check (the ppq.apple.com/r/q door is 404 now) + the Apple ID door.
hit "verifyReceipt" "https://buy.itunes.apple.com/verifyReceipt" -X POST -d '{"receipt-data":"fake"}' -H 'Content-Type: application/json'
idmsa=$(curl -sS -m 12 -o /dev/null -D - "https://idmsa.apple.com/appleauth/auth/signin" 2>/dev/null | tr -d '\r')
printf '%-28s %s  %s\n' "idmsa signin" "$(echo "$idmsa" | head -1)" "$(echo "$idmsa" | grep -i 'x-apple-id-session-id' | cut -c1-60)"
# 10. The DDI without Xcode: doronz88 mirrors Apple's own signed images.
hit "DDI repo releases" "https://api.github.com/repos/doronz88/DeveloperDiskImage/releases/latest" -H 'Accept: application/vnd.github+json'

echo
echo "== B. The phone's hidden services (needs the phone on a network) =="
# B1. Is the tunnel port even open? (49152 = RemotePairing/RSD after a start)
if [ -n "${FREEFALL_PHONE_IP:-}" ]; then
  if nc -z -G 3 "$FREEFALL_PHONE_IP" 49152 2>/dev/null; then echo "RSD port 49152 open at $FREEFALL_PHONE_IP"; else echo "RSD port 49152 closed/unreachable at $FREEFALL_PHONE_IP"; fi
else
  echo "RSD port check skipped (set FREEFALL_PHONE_IP in tools/local.env)"
fi
if [ -z "$PHONE_UDID" ]; then
  echo "Phone probes skipped (set FREEFALL_PHONE in tools/local.env)"
  exit 0
fi
# B2. CoreDevice over the tunnel (works with the pairing Freefall already has)
if xcrun devicectl --timeout 20 device info details --device "$PHONE_UDID" --json-output "$TMP/dev.json" -q 2>"$TMP/dev.err"; then
  echo "devicectl details: OK ($(python3 -c "import json;d=json.load(open('$TMP/dev.json'))['result'];hw=d.get('properties',{}).get('hardware',{});print(hw.get('marketingName','?'), d.get('properties',{}).get('software',{}).get('osVersionNumber','?'))" 2>/dev/null))"
else
  echo "devicectl details: unreachable ($(head -c 90 "$TMP/dev.err" | tr '\n' ' '))"
fi
# B3. The file domains devicectl opens without a full backup:
#     systemCrashLogs = every crash log of the phone; appDataContainer = any app's
#     own box (the identifier is its bundle id). Arbitrary paths go through the
#     lockdown file_relay instead (payload in research_notes/2026-12-28-ios-service-exploits.md).
if xcrun devicectl --timeout 25 device copy from --device "$PHONE_UDID" --domain-type systemCrashLogs --source "." --destination "$TMP/crashes" -q 2>"$TMP/cp.err"; then
  echo "crash logs: OK ($(ls "$TMP/crashes" 2>/dev/null | wc -l | tr -d ' ') files)"
else
  echo "crash logs: $(head -c 90 "$TMP/cp.err" | tr '\n' ' ')"
fi
if xcrun devicectl --timeout 25 device copy from --device "$PHONE_UDID" --domain-type appDataContainer --domain-identifier dev.freefall.app --source "." --destination "$TMP/ffbox" -q 2>"$TMP/cp2.err"; then
  echo "freefall container: OK ($(ls "$TMP/ffbox" 2>/dev/null | wc -l | tr -d ' ') items)"
else
  echo "freefall container: $(head -c 90 "$TMP/cp2.err" | tr '\n' ' ')"
fi
# B4. Hidden lockdown services worth starting when the phone is home (payloads in
#     research_notes/2026-12-28-ios-service-exploits.md):
#       com.apple.mobile.file_relay        {"SourceList":["/private/var/..."]}  any path
#       com.apple.mobile.house_arrest      app containers, unlocked by the phone
#       com.apple.mobile.screenshotr       PNG without a screen touch
#       com.apple.mobile.diagnostics_relay {"Request":"Battery"} / IORegistry / MobileGestalt
#       com.apple.instruments.remoteserver.DVTSecureSocketProxy  powerlog (line 3)
#       com.apple.pcapd                    network capture of the phone
#       com.apple.mobile.notification_proxy observe springboard events
#       com.apple.springboardservices      frontmost app without AX
