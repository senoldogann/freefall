# without-mac

Researched 2026-12-25. Every claim names its source; `unclear` means the sources did not settle it.

Yes, this works today. Apps read and press on their own iPhone on iOS 27.0 to 27.3, one report from an iPhone 17 Pro Max included.

What changed: since iOS 26.4 lockdown refuses clients that arrive over a VPN interface, so our CoreDeviceProxy route is dead on the phone. The way in is RemotePairing through a small packet tunnel that sends 10.7.0.1 back to the phone. A paid team signs it without approval or App Group. Without a tunnel (127.0.0.1, own Wi-Fi address, app proxy) iOS refuses by design.

Limits: one VPN at a time, so the Tailscale app stops. On mobile data alone nothing new connects, but an open tunnel survives. The Mac must release the accessibility service first. Longest published run I found: 20 minutes.

Brain: Anthropic's Swift package signs in with App Attest, so the phone calls Claude directly without a key. Max and Ultra plans include $100 and $200 of monthly API credit, Pro none. I estimate $0.003 to $0.03 per task on Sonnet 5.6.

Speed: an exchange should drop from 25 ms to a few milliseconds, saving an estimated 0.1 to 0.2 s per screen read. Thinking time stays.

## Recommendation

Build it in this order. Keep the Mac route; the phone's own route is an addition.

1. Mac, mac/src/way.rs: add the RemotePairing route.
- idevice feature remote_pairing. Enrol once over the lockdown trust: RemotePairingLockdownService::connect(door), into_client, connect(&mut RpPairingFile::generate(<unique name>), "000000"). Keep the record in the Keychain.
- Take the port from _remotepairing._tcp. Keep the control client alive as long as the tunnel.
- Replace way::settings with LockdownClient::connect_rsd for the lock state.
- Checked example: /private/tmp/claude-501/-Users-dogan-Desktop-Freefall/e522ca43-8eee-4b06-b705-e01352dee215/scratchpad/selfop/probe/src/lib.rs (type-checked on macOS only; the folder is temporary).

2. Split the crate. The core (phone, ax, agent, core/*, clipboard) must not depend on usbmuxd, astro-dnssd, security-framework or processes. Make Brain and Hands traits that Swift can implement. Build it for aarch64-apple-ios with idevice default-features = false and "ring".

3. iOS target FreefallRoute (app-extension).
- NSExtensionPointIdentifier com.apple.networkextension.packet-tunnel. Entitlement com.apple.developer.networking.networkextension = [packet-tunnel-provider] on app and extension. No App Group.
- Settings as in Mobile Dive: address 10.7.0.2 mask 255.255.255.255, included route 10.7.0.1/32, MTU 1500, no DNS, no default route. Swap the two addresses, IPv4 TCP only, and allow only the RemotePairing port and the ports it opens.
- App Info.plist: NSLocalNetworkUsageDescription, NSBonjourServices [_remotepairing._tcp, _remotepairing-pairable-host._tcp].

4. App. The Mac sends the record once over the signed channel; store it as AfterFirstUnlockThisDeviceOnly. On Back Tap start the tunnel while the owner speaks: Bonjour on lo0, then the port remembered since boot, then 49152. Keep one tunnel and open every service inside it. Stop it a minute after the task.

5. Handover. The app tells the Mac to let go; the Mac drops its accessibility session and confirms, then the phone opens its own. The reverse when the task ends.

6. Brain. ClaudeForFoundationModels 0.2.4 or later with App Attest, Sonnet 5.6, low effort. Use the Mac while it is reachable and the API otherwise. This is free only if the owner's plan is Max or Ultra, so ask first.

7. Then mobile data: hold a tunnel opened on Wi-Fi, and add the Shortcut with the short data pause.

8. Move the core into the extension only if the one-hour test shows that the app gets suspended.

Leave planned work on a locked phone with the Mac. Repeat the route test after every iOS update.

## Findings

- **An app on the iPhone can read the screen and press in other apps through the phone's own developer services on iOS 27.0 to 27.3, with no computer at run time.** (verified, measurement, 2026-10-14 to 2026-12-23, the plan rests on it)
  Pinky, iPhone 13 mini, iOS 27.0.1: 120 of 120 read-and-tap rounds in 20 minutes, tree read through remoteAXService. Mobile Dive, iPhone 18 Pro, iOS 27.3: 'Test one tap: the target received the tap'. dsh-Go #4147, iPhone 17 Pro Max, iOS 27.3: on Wi-Fi it reads the screen and opens other apps. RoamRun #150, iPhone 15 Pro, iOS 27: a tap landed with the app in the background.
  Source: https://github.com/DIYgod/pinky/blob/e16b867/docs/notes/standalone-phone.md ; https://github.com/PallavAg/mobile-dive/blob/8d90409/Docs/Checks.md ; https://github.com/ccch1mneyyy/dsh-Go/issues/4147 ; https://github.com/mh-mobile/RoamRun/issues/150
- **iOS 26.4 made lockdownd check which interface a client came in on, and it knows VPN interfaces by name.** (verified, code, 2026-02, the plan rests on it)
  The binary diff 26.3 to 26.4 beta 1 adds getifaddrs and the strings 'peer_is_wireless', 'utun', 'Peer is not on a wireless interface.' and 'Could not retrieve list of interfaces; assuming peer is local'.
  Source: https://github.com/blacktop/ipsw-diffs/blob/main/iOS/26_3_23D127__vs_26_4_23E5207q/MACHOS/lockdownd.md
- **On iOS 27 lockdownd (62078) drops sessions that arrive over a VPN interface, so the present route in mac/src/way.rs (LockdownClient, then CoreDeviceProxy) cannot be reused on the phone or over Tailscale.** (verified, measurement, 2026-10-20 and 2026-12-09, the plan rests on it)
  phoness, iPhone 16 Pro, iOS 27.0.1, from the syslog: lockdownd accepted the connection on utun13, got 329 bytes and reset it without reading; the same pairing file worked over Wi-Fi. iphone-cli, iOS 27.2.1 over Tailscale: 62078 'accepts, then closes the connection', 49152 serves.
  Source: https://github.com/medsel06/phoness/blob/3f2d24f/wiki/lessons/ios27-lockdownd-vpn.md ; https://github.com/HyunSeob/iphone-cli/pull/13
- **The replacement is RemotePairing, and our pinned idevice revision 49e9584 already contains it. Everything inside the tunnel stays as it is, except that the lock state must come from LockdownClient::connect_rsd (com.apple.mobile.lockdown.remote.trusted) instead of way::settings.** (verified, code, 2026-12-25, the plan rests on it)
  Order: TCP to the RemotePairing port, attempt_pair_verify, validate_pairing(record), create_tcp_listener, second TCP connection to that port, connect_tls_psk_tunnel_native, Adapter with MSS min(mtu, 8192) - 60, RsdHandshake. I wrote this in the scratch folder and it type-checks against 49e9584 with default-features = false and 'ring' (0 errors, on macOS; not run, not built for iOS). A working MIT version is iphone-cli src/device/remote.rs.
  Source: /private/tmp/claude-501/-Users-dogan-Desktop-Freefall/e522ca43-8eee-4b06-b705-e01352dee215/scratchpad/selfop/probe/src/lib.rs ; https://github.com/HyunSeob/iphone-cli/blob/main/src/device/remote.rs
- **The RemotePairing port is not always 49152. The phone names it only in its own Bonjour record, and only the record on lo0 is certain to be this phone's.** (verified, measurement, 2026-10-22 to 2026-12-21)
  Seen: 54833, 61560, 50022, 55744, 58104. Another listener can hold 49152, accept and stay silent. Mobile Dive reads _remotepairing._tcp on interface lo0 in 27 ms, then tries the port remembered since boot, then 49152; a scan of all 16,382 high ports takes 4.1 to 5.1 s.
  Source: https://github.com/PallavAg/mobile-dive/blob/8d90409/iOS/App/FlightPort.swift ; https://github.com/Leviidev/Henge/issues/67 ; https://github.com/playportdev/playport/issues/55
- **The pairing record can be made in two ways: by the Mac over the lockdown trust it already has, or on the phone itself from iOS 27.** (verified, code, 2026-11-12 to 2026-12-15)
  Mac: service com.apple.dt.remotepairingdeviced.lockdown, PIN 000000; iphone-cli and Pinky saw no prompt, PocketAgent reports a separate trust prompt. Phone: the app advertises _remotepairing-pairable-host._tcp (idevice PairableHost), the owner opens Settings > Privacy & Security > Developer Mode > 'Pair with ...' and types a 6-digit code; it needs Wi-Fi and Local Network permission. A passcode change invalidates the record.
  Source: https://github.com/jkcoxson/idevice/blob/49e9584/idevice/src/remote_pairing/responder.rs ; https://github.com/StikDebug/StikDebug/blob/a70698f/PAIRING.md ; https://github.com/DIYgod/pinky/blob/e16b867/docs/notes/iphone-app.md
- **On iOS 27.3 an app can no longer start a first-time pairing with itself through the tunnel; the phone resets the connection.** (likely, measurement, 2026-12-21)
  SkyPilot, iPhone 15 Pro Max, 27.3 beta (24C5037i): pair-setup over the loopback 'was implemented and tested on iOS 27.3; the device resets the connection'. Using an existing record over its own tunnel worked on the same phone.
  Source: https://github.com/goodday1024/skypilot-iphone/blob/47d77f3/AGENTS.md
- **Nothing in 27.3.1 or the first 27.4 betas points to a new block of this route.** (likely, code, 2026-12-15)
  The 27.3 to 27.3.1 diff lists none of remotepairingdeviced, lockdownd, remoted or NetworkExtension. In 27.4 beta 1 remotepairingdeviced has the same code size (0x9889c), a new version number and two more sandbox calls. Contents were not disassembled.
  Source: https://github.com/ipsw-diffs/ios-27/tree/HEAD/diffs/27_3_24C69_vs_27_4_24D5036h
- **Some phones on iOS 27.3 fail with this method, two reports from an iPhone 17 Pro Max among them, and the cause is not known.** (unclear, community, 2026-11-27 to 2026-12-23)
  siboot #13: 49152 takes the connection and never answers; that phone had never been connected to a computer. slashplayed #180: 'Connection reset by peer' after the update to 24C65, still open. SideStore #1847: an iPad on 27.3 fails while an iPhone with the same setup works.
  Source: https://github.com/FrizzleM/siboot/issues/13 ; https://github.com/paulstraw/slashplayed/issues/180 ; https://github.com/SideStore/SideStore/issues/1847
- **A paid individual team can sign its own packet tunnel at once, with automatic signing and no request to Apple. An App Group is not needed.** (verified, official, 2026-03, the plan rests on it)
  Apple DTS: 'There is no approval process for creating an NE packet tunnel provider. Any paid developer can do that ... add the Network Extension capability to your app and appex, check the Packet Tunnel box, and let its automatic code signing handle the rest.' Apple's table ticks Network extensions for ADP, not for free accounts. Pinky and Mobile Dive pass data with startTunnel options, provider messages and the Keychain.
  Source: https://developer.apple.com/forums/thread/819032 ; https://developer.apple.com/help/account/reference/supported-capabilities-ios/
- **We have to bring our own tunnel: LocalDevVPN is gone from the App Store. Apple also lists reinjecting packets as an unsupported use, so it promises nothing.** (verified, official, 2026-12-10 and 2025-07-22)
  README: 'Sadly, Apple has removed LocalDevVPN from the App Store ... build or sideload it yourself, which needs the VPN entitlement, so a paid Apple Developer account.' TN3120: packets 'are not meant to be dropped or re-injected back into the system'.
  Source: https://github.com/jkcoxson/LocalDevVPN ; https://developer.apple.com/documentation/technotes/tn3120-expected-use-cases-for-network-extension-packet-tunnel-providers
- **A direct connection to 127.0.0.1, ::1 or the phone's own Wi-Fi address is refused by design, for both the control channel and the tunnel.** (verified, code, 2025-12-07 and 2026-11-12, the plan rests on it)
  Decompiled daemon: a connection is rejected if nw_path_is_local() or the path uses the loopback interface. The same check was found in builds from 17.7 to 27.3 beta, 24B5110a (27.2) included. A phone on 27.3 logged 'Rejecting control channel connection originating from local machine'. A successful TCP connect to 127.0.0.1:49152 therefore means nothing.
  Source: https://github.com/EthanArbuckle/iPhone18-3_26.1_23B85_Restore/blob/90aa0cfe59d9682b4265e1354c8b19ec3c7823ab/usr/libexec/remotepairingdeviced/remotepairingdeviced_02.mm#L8016 ; https://github.com/Lakr233/vphone-cli/blob/976138905c22624259054770e420d06deb933405/Research/0_binary_patch_comparison/signing.md ; https://github.com/JosssphZhou/poki/issues/35
- **App proxy and transparent proxy providers are no way around the VPN profile.** (verified, official, 2025-08-19)
  TN3134: app proxy provider on iOS 'managed devices only'; the transparent proxy provider table lists macOS only.
  Source: https://developer.apple.com/documentation/technotes/tn3134-network-extension-provider-deployment
- **The packets can also be turned around outside the phone, by a router or another tailnet node, which keeps the phone's VPN slot free. Every exchange then pays that extra trip.** (likely, code, 2026-09-05 to 2026-12-23)
  An OpenWrt rule swaps source and destination of packets to 10.7.0.1; its README shows a capture. tailrpproxy does the same as a Tailscale subnet route on Linux. A developer also reports RemotePairing over an IKEv2 Personal VPN, which needs a server elsewhere.
  Source: https://github.com/Sirse/luci-app-sidestore-loopback ; https://github.com/eseiker/tailrpproxy ; https://github.com/SideStore/SideStore/issues/1474
- **Only one packet tunnel can be enabled at a time. Starting ours switches the Tailscale app off, and the owner has to turn it on again afterwards.** (verified, official, iOS 27.3 SDK, the plan rests on it)
  Apple: 'Only one enterprise VPN configuration can be enabled on the system at a time.' SDK header for 'enabled': 'Setting this property will disable VPN configurations of other apps.' Mobile Dive: 'you reconnect it afterward'.
  Source: https://developer.apple.com/documentation/networkextension/netunnelprovidermanager ; /Applications/Xcode.app/Contents/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk/System/Library/Frameworks/NetworkExtension.framework/Headers/NEVPNManager.h
- **The app itself can still reach a tailnet while our tunnel runs, because Tailscale can be embedded in userspace without a VPN profile.** (verified, code, 2026-11-06 to 2026-12-07)
  tunnelless: 'No NEPacketTunnelProvider, no NetworkExtension entitlement ... User's own VPN: unaffected', verified on an iPhone with iOS 26.5. TailnetSession: device binary 19.4 MB, WebSockets work through the node's proxy.
  Source: https://github.com/indiagrams/tunnelless ; https://github.com/ohwhen/TailnetSession
- **On mobile data alone no new connection opens. It opens on Wi-Fi, or with data switched off after the tunnel is already up, and an open tunnel keeps working when data returns.** (verified, measurement, 2026-09-10 to 2026-12-21, the plan rests on it)
  The daemon's listener prohibits nw_interface_type_cellular. Mobile Dive: refused in 4 to 7 ms at 4.8, 8.8, 14.7 and 22.7 s on cellular, connected at 36.2 s on Wi-Fi; two connections after a short data toggle took 129 and 164 ms and the session went on over cellular. PocketAgent: a tunnel opened with data off kept working after 5G was restored. Switching data off before the tunnel is up fails.
  Source: https://github.com/PallavAg/mobile-dive/blob/8d90409/Docs/Investigations.md ; https://github.com/Borealin/PocketAgent/blob/619347e/docs/engineering.md ; https://github.com/jkcoxson/LocalDevVPN/issues/31
- **The packet tunnel extension still has 50 MB on iOS 27, and iOS kills it above that without a crash report.** (verified, measurement, 2026-11-12)
  Apple DTS, October 2025: 'AFAICT the limits are unchanged on iOS 26' (50 MiB). Pinky on 27.0.1 was killed at 51,217 and 51,233 KB: 'exceeded mem limit: ActiveHard 50 MB (fatal)', once by a full app list and once by a screenshot with OCR.
  Source: https://developer.apple.com/forums/thread/73148?page=2 ; https://github.com/DIYgod/pinky/blob/e16b867/docs/notes/iphone-app.md
- **A Rust core fits inside the extension, but its sockets skip its own tunnel unless they are bound to the tunnel interface.** (verified, measurement, 2026-10-14 to 2026-11-12)
  RoamRun's Rust library in the provider: 3 to 5 MB, looks and taps worked with other apps in front, binding with IP_BOUND_IF needed, SIGPIPE must be ignored. Pinky's whole Go core: 12 MB connected, 28 MB at most in a 10-step task. The header names virtualInterface (iOS 18) for this. TN3179: packet tunnel providers have local network access regardless of the app's permission.
  Source: https://github.com/mh-mobile/RoamRun/issues/150 ; https://github.com/DIYgod/pinky/blob/e16b867/docs/notes/iphone-app.md ; https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy
- **Both hosts stay alive behind other apps for minutes: the extension by itself, the app only while it holds an audio session. Without audio the app is suspended after 25 to 30 s.** (verified, measurement, 2026-11-11, the plan rests on it)
  Pinky on iOS 27.0.1: extension 20 min, 120/120 rounds, 15 to 17 MB, about +90 mA. App with silent audio 15 min, 90/90, 17 to 39 MB, about +160 mA. App alone suspended after 25 to 30 s. A display stream ran the whole time, which we do not need. Hours, a locked phone and memory pressure were not tested.
  Source: https://github.com/DIYgod/pinky/blob/e16b867/docs/notes/standalone-phone.md
- **The phone most likely serves one accessibility client at a time, so the Mac's session has to end before the phone reads itself.** (likely, measurement, 2026-11-12 to 2026-12-21, the plan rests on it)
  Pinky: remoteAXService never answered while the desktop app held the phone, and answered in 330 to 467 ms once it was paused. Mobile Dive MD-60: 'iOS answers one accessibility client at a time. A Mac with Xcode, Device Hub or Accessibility Inspector attached can hold that place.' Our Session already sends clientNeedsAccessibility:false when dropped.
  Source: https://github.com/DIYgod/pinky/blob/e16b867/docs/notes/iphone-app.md ; https://github.com/PallavAg/mobile-dive/blob/8d90409/Docs/Troubleshooting.md ; /Users/dogan/Desktop/Freefall/mac/src/ax/session.rs
- **After a restart the developer disk image is still there on iOS 27; what has to be redone is starting the tunnel and finding the port. A missing image can only be mounted while the phone is unlocked.** (likely, measurement, 2026-09-23 and 2026-11-08)
  Pinky, iPhone 13 mini, 27.0.1: 'The phone came back with the cryptex 27.2.52.0 already there ... nothing on the Mac mounted it'. StikDebug 3.1.11: it 'only unmounts after an update/reset' from 26.4. Pinky: 'a phone that just restarted mounts nothing until it is unlocked once'. Poki's code comment says the opposite about restarts, without a measurement.
  Source: https://github.com/DIYgod/pinky/blob/e16b867/docs/notes/ios.md ; https://github.com/StikDebug/StikDebug/releases/tag/3.1.11
- **What the owner sees: once the VPN permission with the passcode, afterwards a VPN mark while it runs. The notice 'This device was viewed remotely from Mac' appears for apps that use the screen capture services.** (likely, community, 2026-11-16 to 2026-12-25)
  SkyPilot on 27.3 beta: VPN mark in the status bar. Pinky: adding the VPN configuration asks for the passcode. iphone-use-app, which works from screenshots, sees the notice on every run. Our PLAN.md F1 records that the owner saw nothing with accessibility only, so our 'picture' command is the one likely to trigger it.
  Source: https://github.com/goodday1024/skypilot-iphone/blob/47d77f3/README.md ; https://github.com/EliotAndres/iphone-use-app/blob/193e111/README.md ; /Users/dogan/Desktop/Freefall/PLAN.md
- **iCloud Private Relay should keep working for everything except the traffic inside our tunnel.** (likely, official, 2021-06)
  Apple, WWDC21: 'if your app provides a network extension to add VPN ... your extension won't use Private Relay and neither will app traffic that uses your extension.' We route only 10.7.0.1/32. I found no test of this exact combination.
  Source: https://developer.apple.com/videos/play/wwdc2021/10096/
- **The phone can call Claude directly without an API key in the app, through Anthropic's own Swift package with App Attest.** (verified, official, 2026-12-21, the plan rests on it)
  Docs: 'Anthropic then issues the device a short-lived access token that bills usage to your workspace. The app ships no API key.' Tokens last 1 hour and only send messages and count tokens. README: 'Works in development and production; requires a physical device.' Version 0.2.4 has .sonnet5_6, .opus5_6 and .haiku5_5; fixedEffort is supported and the source always sends cache_control and streams. It is in beta.
  Source: https://platform.claude.com/docs/en/manage-claude/app-attest ; https://github.com/anthropics/ClaudeForFoundationModels
- **App Attest does not work in a packet tunnel extension, so the call to Claude has to be made by the app.** (verified, official, read 2026-12-25, the plan rests on it)
  Apple: 'Action, extensible SSO, and watchOS extensions are supported. All other extension types are not supported, even if the isSupported method property is true.'
  Source: https://developer.apple.com/documentation/devicecheck/establishing-your-app-s-integrity
- **Direct API use costs the owner nothing extra only on a Max, Ultra or Team plan.** (verified, official, 2026-10-07, read 2026-12-25, the plan rests on it)
  'Claude Max, Ultra, and Team plans include monthly credits for the Claude API': $100 for Max, $200 for Ultra; 'Free, Pro, and Enterprise plans aren't eligible.' Claimed at claude.ai > Settings > Billing > API credits by linking a Console organization; unused credit expires monthly; no payment method needed; requests stop when it is used up.
  Source: https://platform.claude.com/docs/en/about-claude/api-credits-for-subscribers
- **One task costs about $0.003 to $0.03 on Sonnet 5.6, twice that on Opus 5.6 and about a twentieth on Haiku 5.5.** (likely, official, read 2026-12-25)
  Prices per million tokens (input, 5 min cache write, cache read, output): Sonnet 5.6 $2, $2.50, $0.10, $10. Opus 5.6 $4, $5, $0.20, $20. Haiku 5.5 $0.10, $0.125, $0.01, $0.50. The task figures are my estimate: 2,300 cached tokens (our system prompt is 4,538 characters, plus apps and links), 450 new and 170 output tokens per call, 1 to 8 calls. $100 would cover roughly 3,000 to 30,000 tasks.
  Source: https://platform.claude.com/docs/en/about-claude/pricing
- **The subscription sign-in does not belong on the phone. claude -p on the Mac still draws from the plan.** (verified, official, 2026-10-30)
  OAuth is 'designed to support ordinary use of Claude Code and other native Anthropic applications'; developers 'should use API key authentication'. Help center: the June 2026 change is paused; signed in with a plan, 'claude -p still draw from your subscription limits'.
  Source: https://code.claude.com/docs/en/legal-and-compliance ; https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan
- **Apple's Private Cloud Compute model is open to an individual developer for free, with a managed entitlement and a daily limit. Its speed and its quality in Turkish are not published.** (verified, official, 2026-10-11 to 2026-12-14)
  Conditions: App Store Small Business Program (Account Holder, Paid Apps agreement), under 2 million downloads, entitlement com.apple.developer.private-cloud-compute; testing 'via TestFlight or ad hoc distribution'. 32K context, three reasoning levels. Developers report hitting the wall at about 500 to 800 requests a day, which also broke Siri AI on that account. Turkish and the EU are listed for Apple Intelligence in general, not for this model by name.
  Source: https://developer.apple.com/private-cloud-compute/ ; https://developer.apple.com/documentation/foundationmodels/adding-server-side-intelligence-with-private-cloud-compute ; https://github.com/MarkMartin2077/Keyoku/issues/26 ; https://support.apple.com/en-us/121115
- **Control from the phone itself answers within a few milliseconds.** (verified, measurement, 2026-11 to 2026-12-21)
  Mobile Dive, iPhone 18 Pro, iOS 27.3: which app is in front 2 to 10 ms on a simple screen, a tap 23 ms including a 20 ms hold, opening an app 48 to 65 ms, the whole connection 172 to 185 ms. Pinky on an iPad: finger down to changed frame 57 to 90 ms on the cable, 77 to 212 ms over Wi-Fi.
  Source: https://github.com/PallavAg/mobile-dive/blob/8d90409/Docs/Checks.md ; https://github.com/DIYgod/pinky/blob/e16b867/docs/notes/ios.md
- **For Freefall that saves roughly 0.1 to 0.2 s per screen read, and more on steps that read several times. The model, iOS animations and our fixed waits stay.** (likely, code, 2026-12-25)
  agent::read asks for the front app and then walks the tree; ax/mod.rs notes that a page 'costs about as many round trips as it has levels'. With 4 to 8 levels that is 5 to 9 exchanges in a row: 125 to 225 ms of network at 25 ms, about 10 to 30 ms at 2 to 3 ms (my assumption). QUIET is 650 ms, KEYBOARD_ARRIVES 250 ms.
  Source: /Users/dogan/Desktop/Freefall/mac/src/agent.rs ; /Users/dogan/Desktop/Freefall/mac/src/ax/mod.rs
- **With the same RemotePairing code the Mac can drive the phone over Tailscale from another network, as long as the phone is on some Wi-Fi when the connection opens.** (verified, measurement, 2026-09-30 to 2026-12-10)
  iphone-cli on iOS 27.2.1, confirmed by a second person: connect 265 to 702 ms, reading and tapping work, still fine after 10 min idle. Refused on cellular only. RoamRun on iOS 27.0: a session opened on Wi-Fi stayed up 1 h 20 min on 5G. Poki on 27.3: the same Wi-Fi to 5G handover worked.
  Source: https://github.com/HyunSeob/iphone-cli/pull/13 ; https://github.com/mh-mobile/RoamRun/pull/40 ; https://github.com/JosssphZhou/poki/blob/977f749/docs/remote-iphone.md
- **The Mac can stay an optional brain without any VPN on the phone, through Tailscale Funnel.** (verified, official, 2026-01-20)
  'Tailscale Funnel is available for all plans' (beta). Ports 443, 8443 and 10000, TLS only, fixed bandwidth limits; relay servers cannot decrypt the traffic. The address is public, so our own signature on every request must hold.
  Source: https://tailscale.com/docs/features/tailscale-funnel

## Options

- **Own packet tunnel plus the Rust core inside the app (RemotePairing)** (take): A small extension only swaps source and destination of packets between 10.7.0.2 and 10.7.0.1. The app links the Rust core as a static library, finds the port on lo0, opens the tunnel and runs the agent loop. The app's audio session keeps it alive during a task. Gains: Works with the Mac off, on any Wi-Fi. No 50 MB limit, no socket binding, App Attest works in the same process. About 0.1 to 0.2 s less per screen read (estimate). Risks: Apple does not support this use and has already closed the lockdown half. An audio interruption can suspend the app. Other VPNs stop meanwhile. Needs: Network Extensions capability on two App IDs, the owner's OK for the VPN once, a RemotePairing record, rustup with the aarch64-apple-ios target (not installed on this Mac).
- **RemotePairing route on the Mac first, also over Tailscale** (take): Add the route to mac/src/way.rs beside lockdown, with the record made over the existing trust. Gains: The same code the phone needs, tested without touching the app. Works when the phone is on another Wi-Fi. Protects us if Apple closes lockdown on Wi-Fi too. Risks: The enrolment may show a trust prompt. On another network each exchange costs the internet round trip. Needs: idevice feature remote_pairing; Tailscale on both devices for use away from home.
- **Rust core inside the packet tunnel extension** (maybe): The provider starts the core, binds its sockets to virtualInterface with IP_BOUND_IF, and talks to the app through provider messages. Gains: iOS does not suspend it, about 90 instead of 160 mA in Pinky's test, and it can hold an open tunnel when the owner leaves Wi-Fi. Risks: Killed above 50 MB without a report; pictures are risky there. App Attest does not work in it, so thinking still needs the app. Needs: The first option working, and proof that the app host is not enough.
- **No tunnel: 127.0.0.1 or the phone's own Wi-Fi address** (drop): Connect the app straight to the RemotePairing port. Gains: No VPN profile at all. Risks: The daemon rejects local paths by design in builds from 17.7 to 27.3 beta. Needs: A jailbreak or patched system.
- **NEAppProxy, transparent proxy, IKEv2 or an outside reflector** (drop): Use another provider type, or let a router or tailnet node turn the packets around. Gains: The router and tailnet variants keep the VPN slot free. Risks: App proxy needs a managed device, transparent proxy is macOS only. Reflectors need another device that is always on, and each exchange pays the trip to it. Needs: An OpenWrt router, a Linux tailnet node or an IKEv2 server.
- **Brain: Claude API from the app with App Attest** (take): ClaudeLanguageModel(name: .sonnet5_6, auth: .appAttest(clientID:), fixedEffort: .low). Cut the streamed text at line ends and act on each line as Brain::next_line does now. Gains: No Mac, no key on the phone, same model as today, covered by the plan's API credit on Max or Ultra. Risks: Not free on a Pro plan. Requests stop when the credit is used up. The package is in beta. Token refresh needs a round trip every hour. Needs: App Attest capability, an app integration at platform.claude.com/keys/app-integrations, the credit claimed at claude.ai, a workspace spend limit.
- **Brain: the owner's Mac over the internet** (maybe): Expose the service with Tailscale Funnel, or embed a userspace Tailscale node in the app. Keep our signature on every request. Gains: Uses the plan's normal limits, no API credit needed. Risks: The Mac must be awake. Funnel gives a public address. An extra detour on every thought. Needs: Funnel turned on for the tailnet, or about 19 MB more in the app.
- **Brain: Apple Private Cloud Compute** (maybe): LanguageModelSession(model: PrivateCloudComputeLanguageModel()) with light reasoning, as a second brain when Claude cannot be reached. Gains: Free, no key, Apple's privacy promise. Risks: Unknown speed and Turkish quality. A daily limit shared with Siri AI. Apple can withdraw the entitlement. Needs: Small Business Program, the entitlement request at developer.apple.com/contact/request/private-cloud-compute, then a measurement.
- **Brain: the subscription sign-in on the phone** (drop): Send Claude Code's sign-in token from the app. Gains: No API credit needed. Risks: Against Anthropic's terms; the account can be limited without notice. Needs: Nothing that is allowed.
- **Start on mobile data with a short data pause** (maybe): The Shortcut that starts Freefall asks the app whether a pause is needed. If yes: tunnel up, Set Cellular Data off, open the control connection, Set Cellular Data on. Gains: Works away from any Wi-Fi without the owner doing anything. Risks: A break in data of a second or more. A failure in between could leave data off. SideStore, iphone-use-app and FakeLocation do this through Shortcuts, but nobody has shown it from Back Tap. Needs: The first option working, and a step that always turns data on again.

## Experiments

- How much time can local control save at most? Steps: Run the same tools/script.sh lines 20 times over the cable and 20 times over Wi-Fi: open Settings, open a page, read, press, read. Log the duration of front_app, walk and each step. The cable stands in for local control. Passes if: The median step is at least 100 ms shorter over the cable. If not, build this for independence from the Mac, not for speed.
- Does RemotePairing carry everything Freefall uses on this iPhone 17 Pro Max? Steps: Enrol from the Mac, note whether the phone asks anything, open the tunnel over Wi-Fi without lockdown, list the services and run the regression sentences. Passes if: The tunnel opens within 0.5 s; remoteAXService, universalhidservice, appservice, pasteboardservice, notification_proxy and lockdown.remote.trusted are offered; the regression set passes.
- Can the phone read and press on itself, and how fast? Steps: Minimal app with the reflector extension and the core. In front and behind Calculator with audio active: open the tunnel 10 times, ask for the front app 100 times, read five pages 20 times each, press 20 keys. Passes if: Opening takes at most 400 ms, the front app at most 10 ms, page reads take at most half the Wi-Fi time, all presses land, and the owner sees no notice except the VPN mark.
- Does it survive an hour, and which host is better? Steps: Read every 10 s and press in Calculator for 60 min, once with the core in the app with audio, once in the extension. Record footprint, reconnects and battery. Include one incoming call. Passes if: No kill, at most one reconnect, under 30 MB in the extension. If only the extension passes, move the core there.
- What works on mobile data? Steps: A: open the tunnel on Wi-Fi, switch to 5G, run a task after 1 min, 1 h and 8 h. B: on 5G only, run the Shortcut: tunnel up, data off, connect, data on. Break it once in the middle. Passes if: A still answers after 1 h. B is ready within 4 s without a question from iOS, and data is on again in every case, also after the break.
- What is left after a restart, and on a locked phone? Steps: Restart with the Mac off, unlock once, press Back Tap. Separately hold a tunnel, lock the phone for 10 min, then try to read, wake and unlock. Passes if: After the restart a task succeeds without any setup step. The locked case is only recorded; it decides whether planned work can ever leave the Mac.
- Do the Mac and the phone hand over cleanly? Steps: Start a task on the phone while the Mac holds its session. Try once without a handover and once with clientNeedsAccessibility:false first. Then go back to the Mac. Passes if: With the handover the phone's first answer comes within 0.5 s, 20 times out of 20, and the Mac works again afterwards without a restart of axauditd.
- Is Claude directly from the phone as fast and as right as through the Mac? Steps: Run the 40 single decisions and ten whole tasks with ClaudeLanguageModel (.sonnet5_6, low effort, App Attest) on Wi-Fi and on 5G with the app in the background. Measure time to the first complete line; read the cost in the Console. Passes if: At least 39 of 40 right, first line at most 0.1 s later than through the Mac on Wi-Fi, average cost under $0.02 per task.
- Is Private Cloud Compute good enough as a second brain? Steps: After the entitlement is granted, log availability and supportedLanguages on the phone, then run the same 40 decisions with light reasoning in Turkish, in front and in the background, and count requests until the limit. Passes if: At least 36 of 40 right with a median under 1.5 s, and it answers while another app is in front.
- What does starting our tunnel do to other connections? Steps: With Tailscale on, Private Relay on and the app's connection to the Mac open, start and stop the tunnel. Watch the connection, Safari's visible address and Settings > VPN. Passes if: The connection to the Mac on the home network survives and Private Relay stays active. Note whether Tailscale has to be switched on again by hand.

## Open questions

- Which Claude plan does the owner have? Max and Ultra include API credit and make the direct route free; Pro does not, and then the Mac or Private Cloud Compute has to think.
- Does the tunnel with its accessibility session survive hours, sleep and a locked screen? The longest published run on a phone is 20 minutes with the screen on.
- Why do some phones on iOS 27.3 fail, two iPhone 17 Pro Max among them, while another iPhone 17 Pro Max works? The owner is on 27.2, so test there first and again right after an update.
- Does making the RemotePairing record from the Mac show a prompt? Two projects saw none, one reports a trust prompt.
- Can the Shortcut behind Back Tap switch mobile data without a confirmation, and what happens if it is interrupted? Nobody has published this for Back Tap.
- How fast is Private Cloud Compute, how good is it in Turkish, and may a developer in Finland use it? Apple publishes no numbers, and its EU note covers Apple Intelligence features in general.
- Will Apple close the packet reflector too? The pairing daemon already refuses local connections, and lockdown got its VPN check in 26.4. I found no Apple statement about it.
- Reddit could not be searched from here, so reports there are missing. The findings rest on GitHub, Apple's and Anthropic's pages, and binary diffs.
