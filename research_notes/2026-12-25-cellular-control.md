# Full screen control on cellular (5G) without Wi-Fi or paid APIs

Built and verified on 2026-12-25 (`feat/cellular-control`).

## Architecture

Instead of routing every RemotePairing accessibility round trip over 5G to the Mac (which iOS blocks for new cellular tunnels and which cost 5–9 RTTs per screen read), screen control runs locally inside the iPhone app while thinking stays on the owner's Mac (free Claude subscription, sealed memory, habits, jobs, consent judge, web search):

1. **Split-tunnel loopback (`ios/Route/RouteProvider.swift`)**: `NEPacketTunnelProvider` routing ONLY `10.7.0.1/32` (`10.7.0.2` <-> `10.7.0.1`). All 5G/Wi-Fi internet traffic bypasses the tunnel completely.
2. **Local RemotePairing engine (`engine/`, `mac/src/alone.rs`, `ios/App/Alone.swift`)**: Discovers `_remotepairing._tcp` on `lo0` (cached port -> fallback `49152`), connects to `10.7.0.1`, holds `remoteAXService`, `universalhidservice`, `appservice`, `pasteboardservice`, `screencapture` and `lockdown.remote.trusted` locally. Uses the Mac's existing `dev.freefall.introduction` pairing record transferred once over the HMAC-authenticated channel into iOS Keychain (`AfterFirstUnlockThisDeviceOnly`) — zero Wi-Fi or USB needed to provision.
3. **Authenticated Tailscale Funnel WebSocket (`mac/src/funnel.rs`, `ios/App/Link.swift`)**: Because iOS allows only one active `NEPacketTunnelProvider` at a time, starting `FreefallRoute` pauses the Tailscale VPN app. The Mac listens on `127.0.0.1:8794` behind `tailscale funnel --https=8443`, exposing only `/ws` (RFC 6455 WebSocket requiring the same 32-byte Keychain HMAC-SHA256 mutual challenge-response) and `/u/<128-bit-token>/*` (tokenized OTA updates + signed `.shortcut`). Everything else returns `404`.
4. **One-round-trip `BridgeDevice` (`mac/src/bridge.rs`, `mac/src/serve/afar.rs`, `mac/src/serve/work.rs`)**: `Agent` runs unchanged on the Mac; `BridgeDevice::read_front` and `read_panel` execute the entire multi-level AX walk + `phone.conceal()` locally on the iPhone (~20 ms) and return the redacted `Screen` in a single round trip — zero passwords, card numbers, IBANs or unrequested codes leave the phone.
5. **5G cold-start Apple Shortcut (`ios/App/CellularIntents.swift`, `tools/make-shortcut.py`)**: Signed with `/usr/bin/shortcuts sign --mode anyone`. `PrepareCellularIntent` opens `FreefallRoute` and returns `"ready"` if already connected or on Wi-Fi (0 ms pause), or `"pause"` on cold cellular start, in which case standard Apple Shortcuts `Set Cellular Data` pauses cellular briefly while `ConnectLocalIntent` connects (~200 ms) and immediately restores cellular. Once open, the session stays alive over 5G (verified by Mobile Dive MD-30 and PocketAgent).
6. **Free weather fallback (`ios/App/Hands.swift`)**: When Apple WeatherKit returns `WDSJWTAuthenticator` error 2, falls back automatically to Open-Meteo (zero key, ~150 ms) instead of opening the Weather app.

## Sources

- `research_notes/2026-12-25-without-mac.md` (Mobile Dive MD-30, PocketAgent, Pinky, Apple TN3120, Apple DTS `NEPacketTunnelProvider`)
- `idevice` `49e9584` (`idevice/src/remote_pairing/mod.rs`, `rp_pairing_file.rs`)
- Tailscale Funnel capability check on this Mac (`tailscale status --json`: `funnel`, ports `443,8443,10000`)
- `/usr/bin/shortcuts sign --mode anyone` on macOS
