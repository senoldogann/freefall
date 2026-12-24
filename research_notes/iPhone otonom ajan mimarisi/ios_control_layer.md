# iOS control layer: how software can see and control any app on a non-jailbroken iPhone (iOS 26 / 27), on the phone itself

Research date: 2026-12-24. Method: web search plus source reading of public repositories cloned on that day. Nothing was run on any device or simulator. All "proof" below is what the authors report or what their code shows; none of it was reproduced here. Target device: owner's iPhone 17 Pro Max, Developer Mode, own developer certificate.

Commits read: [idevice 49e9584](https://github.com/jkcoxson/idevice/tree/49e9584) (2026-12-02), [StikDebug a70698f](https://github.com/StikDebug/StikDebug/tree/a70698f) (2026-12-15), [pymobiledevice3 9a42d13](https://github.com/doronz88/pymobiledevice3/tree/9a42d13) (2026-12-24), [go-ios abba4df](https://github.com/danielpaulus/go-ios/tree/abba4df) (2026-12-18), [WebDriverAgent 30aac06](https://github.com/appium/WebDriverAgent/tree/30aac06) (2026-11-20), [iphone-use-app 193e111](https://github.com/EliotAndres/iphone-use-app/tree/193e111) (2026-11-16), [OpenMinis/iCTRL 3776b77](https://github.com/OpenMinis/iCTRL/tree/3776b77) (2026-12-23), [PocketAgent 619347e](https://github.com/Borealin/PocketAgent/tree/619347e), [ipb 8c227a1](https://github.com/ipbtools/ipb/tree/8c227a1), [wda-localdev-smoke d9513eb](https://github.com/dhuamanilu/wda-localdev-smoke/tree/d9513eb).

## 1. XCUITest / WebDriverAgent runner on the phone, started without a Mac

### Takeaway
Feasible, with working projects: the Developer Disk Image (DDI) is mounted on the phone through a loopback VPN and a RemotePairing (RP) file, then an XCTest runner is started either by the host app over testmanagerd (`idevice` crate) or, per iCTRL, by tapping the runner's icon. On iOS 27 the pairing file can also be generated on the phone, so no computer is needed even once (except to build and sign).

### Cited Findings

**Libraries that implement testmanagerd / DTX / XCTest launch**
- `idevice` has a full XCTest orchestrator: "running XCTest bundles (including WebDriverAgent) on iOS devices through the instruments and testmanagerd protocols... Supports iOS 11+ via lockdown and iOS 17+ via RSD tunnel." It exposes `XCUITestService::run`, `run_until_wda_ready` and `run_until_wda_ready_with_bridge`, and sets iOS 17+ DYLD paths with the config sent via capabilities — [idevice/src/services/dvt/xctest/mod.rs](https://github.com/jkcoxson/idevice/blob/49e9584/idevice/src/services/dvt/xctest/mod.rs); latest XCTest fix [a93e5d6](https://github.com/jkcoxson/idevice/commit/a93e5d6) (2026-12-02), runner env overrides [7de84ba](https://github.com/jkcoxson/idevice/commit/7de84ba) (2026-08-05).
- `pymobiledevice3` implements it in `services/dvt/testmanaged/` (`xcuitest.py`, `dtx_services.py`) — [pymobiledevice3](https://github.com/doronz88/pymobiledevice3/tree/9a42d13/pymobiledevice3/services/dvt/testmanaged). `go-ios` implements it in `ios/testmanagerd/` (`xcuitestrunner.go`) — [go-ios](https://github.com/danielpaulus/go-ios/tree/abba4df/ios/testmanagerd). Both are host-side tools.
- A text search of the SideStore, StikDebug, `minimuxer` and `em_proxy` sources found no testmanagerd/XCTest launcher (only SideStore's own UI tests match). StikDebug does the pairing, tunnel and DDI parts — [StikDebug](https://github.com/StikDebug/StikDebug/tree/a70698f), [minimuxer](https://github.com/jkcoxson/minimuxer).

**Loopback tunnel and pairing**
- From iOS 17.4 developer services (image mounter, dvt, testmanagerd) are behind RSD. On-device path: LocalDevVPN/StosVPN packet reflector (routes `10.7.0.1` back to the device) → CoreDeviceProxy/CDTunnel → RSD with `idevice` in userspace. The pairing file must be RemotePairing format; with a lockdown-format file on iOS 17+ service connections die with EPIPE — [iCTRL README, "How the pieces fit"](https://github.com/OpenMinis/iCTRL/blob/3776b77/README.md).
- "On iOS/iPadOS 27 or later, StikDebug can generate and save its own pairing file without a computer" (Settings → Pair a Device) — [StikDebug PAIRING.md](https://github.com/StikDebug/StikDebug/blob/a70698f/PAIRING.md); code: [OnDevicePairingService.swift](https://github.com/StikDebug/StikDebug/blob/a70698f/StikDebug/Services/OnDevicePairingService.swift) (advertises the phone under `if #available(iOS 27.0, *)`, user taps "Pair with <host>" under Privacy & Security → Developer Mode).
- DDI on iOS 27 is a Cryptex1 image installed over `cryptexd`, not the old image mounter (17.0–26.x use PersonalizedDMG) — [pymobiledevice3 cli-recipes](https://github.com/doronz88/pymobiledevice3/blob/9a42d13/docs/guides/cli-recipes.md). iCTRL switches to the cryptex from iOS 26.4 — [DeveloperDiskImageStore.swift](https://github.com/OpenMinis/iCTRL/blob/3776b77/iCTRLApp/DDI/DeveloperDiskImageStore.swift). `idevice` added cryptexd support in [7305894](https://github.com/jkcoxson/idevice/commit/7305894) (2026-08-24).
- Newer devices whose board is missing from a PersonalizedDMG manifest only work with the Cryptex1 DDI — [same guide](https://github.com/doronz88/pymobiledevice3/blob/9a42d13/docs/guides/cli-recipes.md).

**Working / claimed on-device runners**
- **iCTRL** (strongest): a long-lived XCUITest runner with JSON-RPC on `:8200`, installable with a free Apple ID through SideStore; DDI mounted on the phone by StikDebug or by the iCTRL app; "Tap iCTRLUITests-Runner on the Home Screen, or Start Server in the iCTRL app" — [README](https://github.com/OpenMinis/iCTRL/blob/3776b77/README.md). 750 stars, pushed 2026-12-24. A user report shows it running on iOS 27.2.1, SideStore-signed, DDI mounted, driven from the phone over 127.0.0.1 — [issue #18](https://github.com/OpenMinis/iCTRL/issues/18); another on iOS 16.7.16 — [issue #2](https://github.com/OpenMinis/iCTRL/issues/2). The runner's compat shim states it "is started by testmanagerd and takes its configuration from the environment" — [XCTCompatShim.m](https://github.com/OpenMinis/iCTRL/blob/3776b77/iCTRLCompat/XCTCompatShim.m).
- **PocketAgent**: optional WDA companion launched by the main app over LocalDevVPN + RP file (iOS 26+); its logs refer to a `wda_ready` event — [README](https://github.com/Borealin/PocketAgent/blob/619347e/README.md), [docs/engineering.md](https://github.com/Borealin/PocketAgent/blob/619347e/docs/engineering.md).
- **wda-localdev-smoke**: SwiftUI prototype that launches an installed WDA through `idevice` + LocalDevVPN; its README says USB-less operation still has to be tested on a device, so it is not proof — [README](https://github.com/dhuamanilu/wda-localdev-smoke/blob/d9513eb/README.md).
- **PhoneAgent** (Rounak Jain) has an in-app XCTest-hosted design but its documented start is from Xcode on a Mac — [README](https://github.com/rounak/PhoneAgent/blob/49d79ea/README.md).
- Packaging requirements: the runner must not carry embedded `Frameworks/XC*` (use the device's frameworks) — [Appium guide](https://github.com/appium/appium-xcuitest-driver/blob/master/docs/guides/run-preinstalled-wda.md); the nested `.xctest` must be signed separately with the runner's bundle id or it crashes at launch — [iCTRL README](https://github.com/OpenMinis/iCTRL/blob/3776b77/README.md).

**What iOS 27.x changed or broke**
- A `devicectl`-launched XCTest runner never backgrounds and never starts its HTTP server on the Xcode 27 stack; Appium disables that fallback on iOS 27+ and launches over RemoteXPC process control — [appium #22636](https://github.com/appium/appium/issues/22636), [guide](https://github.com/appium/appium-xcuitest-driver/blob/master/docs/guides/run-preinstalled-wda.md).
- StikDebug user reports on iOS 27.x: tunnel/pairing failures (`missing field public_key`, TLS timeout on 27.2/27.2.1) and stale stored pairing files; reinstall + fresh file fixed it for some — [#471](https://github.com/StikDebug/StikDebug/issues/471), [#476](https://github.com/StikDebug/StikDebug/issues/476), [#504](https://github.com/StikDebug/StikDebug/issues/504), [PR #479](https://github.com/StikDebug/StikDebug/pull/479).
- On iOS 27.0.1 (iPhone 15 Pro, LocalDevVPN 1.3.0), with cellular on and Wi-Fi not associated, the first loopback TCP connection is refused (RST) — [PocketAgent engineering.md](https://github.com/Borealin/PocketAgent/blob/619347e/docs/engineering.md); same limit: "iOS refuses new loopback VPN connections on cellular data" — [iphone-use-app README](https://github.com/EliotAndres/iphone-use-app/blob/193e111/README.md).
- A reported "iOS 27.2.1 ignores XCTest taps" bug turned out to be a foldable's second display, not iOS — [iCTRL #18](https://github.com/OpenMinis/iCTRL/issues/18).

**Lifetime, lock, overlay, passcode**
- The DDI does not survive a reboot; after every restart it must be remounted and the runner relaunched — [iCTRL README](https://github.com/OpenMinis/iCTRL/blob/3776b77/README.md).
- A runner launched by Xcode "keeps running after the test session detaches, so you can quit Xcode and keep using the API" — same README.
- Screen sleep does not stop the runner (read-only calls still work with the display off), `unlock` cannot enter a passcode, and Auto-Lock "Never" is advised for long unattended runs; all notification actions except Deny need an unlocked phone — same README.
- The first UI-automation session may ask for the device passcode, and may ask again after a reboot — same README; [PocketAgent README](https://github.com/Borealin/PocketAgent/blob/619347e/README.md) says the same for WDA.
- The system overlay "Automation Running - Hold both volume buttons to stop" appears when automation mode is enabled — [iCTRL issue #2](https://github.com/OpenMinis/iCTRL/issues/2).
- The runner has no UI; it serves HTTP in the background and needs Local Network and Notification permission — [iCTRL README](https://github.com/OpenMinis/iCTRL/blob/3776b77/README.md).
- Long-running test sessions screen-record themselves by default and can leave tens of GB under testmanagerd's `tmp/Attachments`; iCTRL disables this (`ScreenRecordingDisabler.m`) — same README.

### Inferences
- For a self-contained agent app: pair on device (iOS 27), mount the Cryptex DDI with `idevice`, then launch a runner with `XCUITestService::run_until_wda_ready` or iCTRL's runner. All pieces exist in MIT/Apache code (idevice MIT, iCTRL Apache-2.0; StikDebug and iphone-use-app are AGPL-3.0).
- Once the runner is up it is reachable on 127.0.0.1 and no longer depends on the VPN for requests (iCTRL clients connect to 127.0.0.1:8200). The VPN is needed to mount the DDI and to (re)launch through idevice. Whether an idevice-launched runner survives the launcher closing its testmanagerd connection is not established (the idevice API keeps a background task holding the session).
- The runner can use the network (it is an HTTP server and iCTRL offers LAN mode). It can run Vision OCR (iCTRL does).

### Gaps
- No measured multi-day lifetime for any runner. No jetsam/memory-pressure data for XCTest runners on iOS 26/27.
- No evidence either way that an XCTest runner can use the microphone or Apple Foundation Models.
- The tap-the-icon launch is claimed by iCTRL but not independently confirmed, and how it behaves on iOS 26 vs 27 is not stated. A web search summary said some write-up reports the opposite for WDA (killed on tap with no host attached); that page was not identified. The [Appium guide](https://appium.github.io/appium-xcuitest-driver/latest/guides/run-preinstalled-wda/) documents only host-side launches.
- Targeted Reddit/X searches for people running WDA with no computer were not exhausted; web search surfaced GitHub projects only.

## 2. Speed of XCUITest internals and how to make them fast

### Takeaway
With private-API event synthesis and bounded snapshots, XCTest control is fast: about 280 ms per tap and about 0.4–0.6 s per UI-tree read on real devices. Stock WDA defaults (10 s idle wait, 2 s animation cool-off) are much slower.

### Cited Findings
- iCTRL measured (device model not stated): synthesized taps ~280 ms median; visible-screen tree p50 416 ms / p90 593 ms across 8 apps (`visible_only`, `max_children:50`); on-device Vision OCR ~0.5 s; runner IPA ~1 MB. Its WDA comparison figures are explicitly estimates, not measurements — [iCTRL README](https://github.com/OpenMinis/iCTRL/blob/3776b77/README.md).
- Source comments with measurements: a WeChat tree cost 5–6.5 s per snapshot vs 169 ms for a settled 120-node tree; a 173-node Settings page_source 652 ms; element queries took 5245 ms (WeChat search field) and 69865 ms (long-scrolled X timeline), so iCTRL answers lookups from one bounded snapshot instead; screenshot grab ~106 ms; screenshot+OCR ~700 ms; a quiescence-waiting action measured 6230 ms — [ActionHandler.swift](https://github.com/OpenMinis/iCTRL/blob/3776b77/iCTRLUITests/ActionHandler.swift), [iCTRLUITests.swift](https://github.com/OpenMinis/iCTRL/blob/3776b77/iCTRLUITests/iCTRLUITests.swift), [ForegroundApp.m](https://github.com/OpenMinis/iCTRL/blob/3776b77/iCTRLUITests/ForegroundApp.m).
- Faster screenshot: ask testmanagerd directly (`XCTRunnerDaemonSession requestScreenshotWithRequest:withReply:`) for JPEG instead of `XCUIScreen` (~100 ms or more) — [VideoStreamer.swift](https://github.com/OpenMinis/iCTRL/blob/3776b77/iCTRLUITests/VideoStreamer.swift), [ObjCException.h](https://github.com/OpenMinis/iCTRL/blob/3776b77/iCTRLUITests/ObjCException.h).
- Fast input: `XCSynthesizedEventRecord` / `XCPointerEventPath` bypass XCUITest quiescence waits — [iCTRL README](https://github.com/OpenMinis/iCTRL/blob/3776b77/README.md); batching taps into one record saves "most of a tap's cost" — [FastActionHandler.swift](https://github.com/OpenMinis/iCTRL/blob/3776b77/iCTRLUITests/FastActionHandler.swift).
- WDA defaults: `waitForIdleTimeout = 10`, `animationCoolOffTimeout = 2`, `shouldUseCompactResponses = YES`, max typing frequency 60, MJPEG 10 fps / quality 25 / scaling 100 — [FBConfiguration.m](https://github.com/appium/WebDriverAgent/blob/30aac06/WebDriverAgentLib/Utilities/FBConfiguration.m).
- WDA skips quiescence when `waitForIdleTimeout` is ~0, by swizzling `waitForQuiescenceIncludingAnimationsIdle…` — [XCUIApplicationProcess+FBQuiescence.m](https://github.com/appium/WebDriverAgent/blob/30aac06/WebDriverAgentLib/Categories/XCUIApplicationProcess+FBQuiescence.m).
- WDA snapshot tuning: `snapshotMaxDepth`, `snapshotMaxChildren` custom parameters and a swizzled `-[XCAXClient_iOS requestSnapshotForElement:attributes:parameters:error:]` — [FBConfiguration.m](https://github.com/appium/WebDriverAgent/blob/30aac06/WebDriverAgentLib/Utilities/FBConfiguration.m), [XCAXClient_iOS+FBSnapshotReqParams.m](https://github.com/appium/WebDriverAgent/blob/30aac06/WebDriverAgentLib/Categories/XCAXClient_iOS+FBSnapshotReqParams.m); runtime settings in [FBSettingsHandler.m](https://github.com/appium/WebDriverAgent/blob/30aac06/WebDriverAgentLib/Commands/FBSettingsHandler.m); screenshot via `_XCT_requestScreenshot` in [FBScreenshot.m](https://github.com/appium/WebDriverAgent/blob/30aac06/WebDriverAgentLib/Utilities/FBScreenshot.m).

### Inferences
- An agent step is dominated by the model, not control: ~0.1 s screenshot + ~0.3 s tap vs ~1–2 s model latency (see §3 benchmark).
- Set WDA `waitForIdleTimeout=0`, `animationCoolOffTimeout=0`, and bound snapshot depth/children, or use iCTRL which already does the equivalent.

### Gaps
- No published typing-speed or swipe-latency measurement on a real iOS 26/27 device was found.
- No independent (third-party) benchmark of iCTRL or WDA numbers.

## 3. Existing iPhone agents (late 2026)

### Takeaway
Three open-source agents already run on the iPhone itself (iphone-use-app, PocketAgent, iCTRL as the control layer); most popular frameworks still need a Mac attached.

### Cited Findings
License, last push and stars are from the GitHub API on 2026-12-24.

| Project | How it controls iOS | Mac at run time | Speed | License / last push / stars |
|---|---|---|---|---|
| [EliotAndres/iphone-use-app](https://github.com/EliotAndres/iphone-use-app) | CoreDevice over loopback VPN: DisplayService stream / screencapture + HID; no XCTest; iOS 26+ claimed, author's full-run target is iOS 27 on 16 Pro | No (once, to make pairing file) | PNG screenshot ~0.9 s ([code](https://github.com/EliotAndres/iphone-use-app/blob/193e111/iPhoneUse/Device/DeviceSession%2BServices.swift)); model decision median 0.9–2.1 s (measured from a Mac, Nov 2026) | AGPL-3.0 / 2026-11-16 / 55 |
| [Borealin/PocketAgent](https://github.com/Borealin/PocketAgent) | Default: DDI CoreDevice services + axAudit tree; optional WDA companion | No (setup only) | not published | MIT / 2026-11-10 / 0 |
| [OpenMinis/iCTRL](https://github.com/OpenMinis/iCTRL) | On-device XCUITest runner, JSON-RPC; control layer for agents | No | see §2 | Apache-2.0 / 2026-12-24 / 750 |
| [rounak/PhoneAgent](https://github.com/rounak/PhoneAgent) | XCTest-hosted actions | Yes (documented start from Xcode) | not published | MIT / 2026-12-08 / 820 |
| [zai-org/Open-AutoGLM](https://github.com/zai-org/Open-AutoGLM) | WebDriverAgent | Yes (host computer) | not checked | Apache-2.0 / 2026-03-06 / 26.8k |
| [droidrun/mobilerun](https://github.com/droidrun/mobilerun) | iOS method not found in README excerpt | not verified | — | MIT / 2026-12-23 / 10.5k |
| [minitap-ai/mobile-use](https://github.com/minitap-ai/mobile-use) | iOS: macOS only | Yes | — | Apache-2.0 / 2026-12-23 / 3.5k |
| [mobile-next/mobile-mcp](https://github.com/mobile-next/mobile-mcp) | simulators / real devices via host platform tools | Yes (host) | — | Apache-2.0 / 2026-12-24 / 11.6k |
| [callstack/agent-device](https://github.com/callstack/agent-device) | XCTest for physical iOS | Yes (host CLI) | — | MIT / 2026-12-24 / 5.9k |
| [web-infra-dev/midscene](https://github.com/web-infra-dev/midscene) | WebDriverAgent ([docs](https://www.midscenejs.com/platforms/ios)); also an ESP32 adapter | Yes for WDA | — | MIT / 2026-12-24 / 16k |
| [jfarcand/mirroir-mcp](https://github.com/jfarcand/mirroir-mcp) | macOS iPhone Mirroring + OCR ([HN](https://news.ycombinator.com/item?id=47049130)) | Yes | — | Apache-2.0 / 2026-12-20 / 608 |
| [ipbtools/ipb](https://github.com/ipbtools/ipb) | CoreDevice private services, iOS 27+ only, no XCTest | Yes (devicectl host) | see §4 | MIT / 2026-11-10 / 20 |
| [onehumanbeing/esp32-iphone-agent](https://github.com/onehumanbeing/esp32-iphone-agent) | AirPlay mirroring to ESP32-S3 + USB/BLE HID with AssistiveTouch | No (needs ~$7 board) | not measured here | MIT / 2026-12-24 / 6.4k |

- iphone-use-app benchmark (one screenshot → one tool call, Nov 2026): Claude Haiku 5.5 91% correct, 1.3 s median; Sonnet 5.5 91%, 1.2 s; Opus 5 95%, 2.1 s; 22 decisions per row — [README](https://github.com/EliotAndres/iphone-use-app/blob/193e111/README.md).
- iphone-use-app shipped a fix for a kill by iOS for "exceeding limit of 80% cpu over 60 seconds" (heartbeat busy loop) and keeps the app alive in background with location "Always" plus silent audio — same README.
- Other forks/variants: [CHU1PC/iphone-use](https://github.com/CHU1PC/iphone-use) (voice agent on iCTRL), [wynx1123/iCTRL](https://github.com/wynx1123/iCTRL), [kejun/iCTRL](https://github.com/kejun/iCTRL).

### Inferences
- iphone-use-app (architecture, AGPL) and iCTRL (runner, Apache-2.0) are the two best starting points.

### Gaps
- Speed and iOS method for mobilerun, mobile-mcp and agent-device were judged from README excerpts only.

## 4. Alternatives, especially CoreDevice / DVT services without XCTest

### Takeaway
Yes: on iOS 27 the DDI's CoreDevice services can take screenshots, stream the screen, tap/drag/type and launch apps with no XCTest runner, and this has been done from an app on the same phone. On iOS 26 and earlier, CoreDevice remote control/streaming is refused and touch is unproven, so use XCTest there.

### Cited Findings

**CoreDevice services (no XCTest)**
- Services: `com.apple.coredevice.screencaptureservice` (screenshot PNG; screen recording with Xcode 27.3 DDI), `displayservice` (HEVC media stream), `com.apple.coredevice.hid.indigo` (buttons, digitizer), `com.apple.coredevice.hid.universalhidservice` (raw HID reports: touchscreen up to 5 contacts, virtual keyboard), app service (launch), pasteboard — [hid_service.py](https://github.com/doronz88/pymobiledevice3/blob/9a42d13/pymobiledevice3/remote/core_device/hid_service.py), [screen_capture_service.py](https://github.com/doronz88/pymobiledevice3/blob/9a42d13/pymobiledevice3/remote/core_device/screen_capture_service.py), [idevice hid.rs](https://github.com/jkcoxson/idevice/blob/49e9584/idevice/src/services/core_device/hid.rs), [idevice display_stream](https://github.com/jkcoxson/idevice/tree/49e9584/idevice/src/services/core_device/display_stream).
- On-phone proof: iphone-use-app screenshots, taps, swipes, presses Home, types and launches apps on the phone it runs on — [probe.rs](https://github.com/EliotAndres/iphone-use-app/blob/193e111/idevice-patch/probe.rs), [DeviceSession+Services.swift](https://github.com/EliotAndres/iphone-use-app/blob/193e111/iPhoneUse/Device/DeviceSession%2BServices.swift).
- On-phone proof 2: iPhone 12 mini, iOS 27.0 (24A437): screenshot, touch, app launch and Home through the on-phone RP tunnel without XCTest or WDA — [PocketAgent devicehub-control.md](https://github.com/Borealin/PocketAgent/blob/619347e/docs/devicehub-control.md).
- **Media-stream gate (sources conflict).** `universalhidservice` input is silently dropped unless a displayservice media stream is active — [idevice hid.rs header](https://github.com/jkcoxson/idevice/blob/49e9584/idevice/src/services/core_device/hid.rs), [pmd3 hid_service.py](https://github.com/doronz88/pymobiledevice3/blob/9a42d13/pymobiledevice3/remote/core_device/hid_service.py), [go-ios PR #849](https://github.com/danielpaulus/go-ios/pull/849). idevice says the gate covers buttons and keyboard too. But Indigo digitizer tap/drag/pinch/home-gesture work **without** a stream on iOS 27.2.1 — [pmd3 PR #2241](https://github.com/doronz88/pymobiledevice3/pull/2241) (merged 2026-12-02) — and PocketAgent "disproved" the requirement for ordinary touch on iOS 27.0 / DDI 27A5252f — [devicehub-control.md](https://github.com/Borealin/PocketAgent/blob/619347e/docs/devicehub-control.md).
- A nil error only means the report was written; the device never acknowledges — [go-ios #849](https://github.com/danielpaulus/go-ios/pull/849). Reports sent too soon after stream start are dropped; 0.5 s settle used (0.1 s enough on iPhone 15 Pro, iPhone 11 needed 0.4 s) — [hid_service.py](https://github.com/doronz88/pymobiledevice3/blob/9a42d13/pymobiledevice3/remote/core_device/hid_service.py).
- **iOS 26:** "Pre-27 devices reject remote control (9021)"; iphone-use-app then continues without a stream, assuming it is not needed — [probe.rs](https://github.com/EliotAndres/iphone-use-app/blob/193e111/idevice-patch/probe.rs). pmd3 serve-vnc/serve-web need iOS 27+ — [cli-recipes](https://github.com/doronz88/pymobiledevice3/blob/9a42d13/docs/guides/cli-recipes.md). ipb dropped iOS 26 as unverified and notes the pointer-gesture service was absent there — [ipb README](https://github.com/ipbtools/ipb/blob/8c227a1/README.md). iphone-use-app's README nevertheless says "iOS 26 or later".
- **Latency (from code, not a benchmark):** PNG screenshot ~0.9 s; the live HEVC stream replaces it with the latest decoded frame; iphone-use-app's tap includes a 300 ms gate wait (only when no stream is held), ≥60 ms hold and a 500 ms flush sleep; a fresh service connection per call because the capture service drops after one or two shots — [probe.rs](https://github.com/EliotAndres/iphone-use-app/blob/193e111/idevice-patch/probe.rs), [LiveScreen.swift](https://github.com/EliotAndres/iphone-use-app/blob/193e111/iPhoneUse/Device/LiveScreen.swift).
- **UI tree without XCTest:** DVT/RSD service `com.apple.accessibility.axAuditDaemon.remoteAXService` returns accessibility snapshots — [ipb_ax.py](https://github.com/ipbtools/ipb/blob/8c227a1/Sources/ipb_ax.py); PocketAgent does a bounded AX graph traversal with it on the phone. ipb on iOS 27.0: Settings root returns 13 AX nodes at depth 1 vs 176 XCTest nodes at depth 21 (matching frames); query median 186 ms vs 2710 ms, different field scopes — [devicehub-control.md](https://github.com/Borealin/PocketAgent/blob/619347e/docs/devicehub-control.md). pmd3 also implements it in [accessibilityaudit.py](https://github.com/doronz88/pymobiledevice3/blob/9a42d13/pymobiledevice3/services/accessibilityaudit.py).
- **Limits:** ipb could not tap some system dialogs that Apple's Device Hub can (root cause open) — [devicehub-control.md](https://github.com/Borealin/PocketAgent/blob/619347e/docs/devicehub-control.md). HID typing is US-layout ASCII only in iphone-use-app ([probe.rs](https://github.com/EliotAndres/iphone-use-app/blob/193e111/idevice-patch/probe.rs)); PocketAgent writes Unicode through the device pasteboard service and pastes (portrait only) — [devicehub-control.md](https://github.com/Borealin/PocketAgent/blob/619347e/docs/devicehub-control.md).
- iOS shows "Device Hub: This device was viewed remotely from Mac" each run; only one VPN can be active, so Tailscale etc. stop — [iphone-use-app README](https://github.com/EliotAndres/iphone-use-app/blob/193e111/README.md).
- DVT "screenshot service" older path also exists in idevice (`screenshotr.rs`) — [idevice services](https://github.com/jkcoxson/idevice/tree/49e9584/idevice/src/services).

**Bluetooth / USB HID (ESP32) + AssistiveTouch**
- ESP32-S3 (~$7) as AirPlay receiver (eyes) and USB/BLE HID (hands) with AssistiveTouch; no Mac, no developer account — [Espressif blog, Dec 2026](https://developer.espressif.com/blog/2026/12/esp32-s3-usb-hid-iphone-agent/), [repo](https://github.com/onehumanbeing/esp32-iphone-agent), [Hackaday 2026-10-14](https://hackaday.com/2026/10/14/ai-controls-iphone-via-esp32/). Reported limits: ASCII keyboard input, no landscape apps, recalibration after changing tracking speed (from search summary of project pages; verify in README).
- A variant uses BLE mouse/keyboard with USB screen capture — [ghbhiee/iphone-hil](https://github.com/ghbhiee/iphone-hil).

**ReplayKit broadcast extension (capture only)**
- `RPBroadcastSampleHandler` and `RPSystemBroadcastPickerView` are **deprecated in iOS 27** ("No longer supported"; use ScreenCaptureKit `SCContentSharingPicker`) — [Apple docs](https://developer.apple.com/documentation/replaykit/rpbroadcastsamplehandler), [picker](https://developer.apple.com/documentation/replaykit/rpsystembroadcastpickerview).
- Broadcast upload extensions have a ~50 MB memory limit (developer reports) — [Apple forum 651367](https://developer.apple.com/forums/thread/651367).

**Voice Control / Switch Control / Full Keyboard Access / iPhone Mirroring**
- iOS 27 Voice Control gains natural-language targeting (announced May 2026; English US/CA/UK/AU) — it is a user-facing voice interface — [MacRumors](https://macrumors.com/2026/05/19/new-accessibility-features-with-apple-intelligence/).
- iPhone Mirroring automation requires a Mac (mirroir-mcp) — [HN](https://news.ycombinator.com/item?id=47049130).

### Inferences
- Ranking for a Mac-free personal agent:
  1. **CoreDevice over loopback (iOS 27): proven** on-phone (screenshot, stream, touch, keys, launch). Free, no runner, no passcode/XCTest automation mode, agent stays a normal app (network, mic, on-device models available to it).
  2. **On-device XCUITest runner (iOS 26 and 27): proven by project reports**; richer UI tree, measured speeds; needs DDI, extra signed app(s), "Automation Running" overlay.
  3. **Hybrid (recommended):** CoreDevice for capture/input, XCTest or axAudit for the element tree.
  4. ESP32 HID + AirPlay: proven, costs hardware, coarse (vision only).
  5. ReplayKit: capture only, deprecated in iOS 27, user-started.
  6. iPhone Mirroring: needs a Mac.
  7. Voice Control / Switch Control / Full Keyboard Access driven by an app, or private accessibility frameworks from a development-signed app: no working proof found.
- Turkish text needs the pasteboard route (or WDA/XCTest typing), not US-layout HID.
- The per-action latency of CoreDevice can likely be cut well below iphone-use-app's by holding one stream and persistent HID connections (the 500 ms flush and reconnect are implementation choices).
- The system dialog limitation matters for permission prompts and payment sheets.

### Gaps
- No measured stream frame rate or glass-to-frame latency for on-phone DisplayService capture.
- No evidence whether CoreDevice capture/HID works while the phone is locked.
- No on-phone test on iPhone 17 Pro Max found (proofs: 16 Pro, 12 mini, 15 Pro).
- Private accessibility frameworks / IOHIDEvent posting from a normal development-signed app: not researched beyond finding no project that does it.
- Switch Control and Full Keyboard Access automation: no source found.

## 5. Signing: free Apple ID vs paid account, on-device refresh

### Takeaway
A paid account is clearly better here: it can sign a Network Extension (own loopback VPN inside the agent app); a free team cannot, expires every 7 days and is capped at 3 apps.

### Cited Findings
- Free Personal Team: up to 10 App IDs (expire after 7 days), up to 3 devices, up to 3 apps per device, provisioning profiles expire 7 days from issuance — [Apple: About your developer account](https://developer.apple.com/help/account/basics/about-your-developer-account).
- "Network extensions" is checked for ADP and Enterprise but not for the free "Apple Developer" column — [Apple supported capabilities (iOS)](https://developer.apple.com/help/account/reference/supported-capabilities-ios).
- iphone-use-app: paid team → built-in packet-tunnel VPN (`com.apple.developer.networking.networkextension = packet-tunnel-provider`); free → build with `BUILTIN_VPN=NO`, use App Store LocalDevVPN, re-sign every 7 days — [README](https://github.com/EliotAndres/iphone-use-app/blob/193e111/README.md), [entitlements](https://github.com/EliotAndres/iphone-use-app/blob/193e111/iPhoneUse/iPhoneUse.entitlements). No other special entitlement is used for the CoreDevice path; iCTRL also states no privileged entitlement is involved — [iCTRL README](https://github.com/OpenMinis/iCTRL/blob/3776b77/README.md).
- On-device refresh: SideStore re-signs and refreshes on the phone (iCTRL: "Certificates last 7 days. Open SideStore and refresh before they" expire; only the latest SideStore signs the nested `.xctest`) — [iCTRL README](https://github.com/OpenMinis/iCTRL/blob/3776b77/README.md), [SideStore](https://github.com/SideStore/SideStore). SideStore users report refresh failures with LocalDevVPN, with a tunnel-IP change as workaround — [SideStore #1460](https://github.com/SideStore/SideStore/issues/1460).
- Paid-team signing script for the runner: [Scripts/sign-ipa.sh](https://github.com/OpenMinis/iCTRL/blob/3776b77/Scripts/sign-ipa.sh).

### Inferences
- With a paid account: one Xcode install from a Mac (or CI-built IPA), built-in VPN, no weekly refresh. On iOS 27 pairing and DDI mounting can then happen entirely on the phone.
- On free: agent app + runner use 2 of the 3 slots (LocalDevVPN from the App Store does not count).

### Gaps
- Paid development profile validity (commonly 12 months) was not verified from an Apple page in this session.

### Open risks (cross-cutting, all routes)
The whole developer-services route rests on undocumented Apple interfaces that change between iOS releases.

- ipb warns it talks to undocumented Apple interfaces that could change — [ipb](https://github.com/ipbtools/ipb).
- iOS 27.x pairing/tunnel breakage reports — [StikDebug #471](https://github.com/StikDebug/StikDebug/issues/471), [#504](https://github.com/StikDebug/StikDebug/issues/504).
- Reboot unmounts the DDI — [iCTRL README](https://github.com/OpenMinis/iCTRL/blob/3776b77/README.md). First DDI mount needs internet for Apple's signing ticket — same.
- Pairing file grants full developer access to the phone; keep it private — [StikDebug PAIRING.md](https://github.com/StikDebug/StikDebug/blob/a70698f/PAIRING.md).

What to do about it (inference):
- Pin the iOS version that works; test each update before installing. Protect the pairing file and any runner HTTP port (stock WDA is unauthenticated HTTP per iCTRL's comparison); an agent with full phone control needs confirmation steps for payments/messages.

Unknown:
- Behaviour after iOS 27.3+ updates is unknown beyond one PocketAgent mention of an iOS 27.3 inventory and iCTRL activity up to 2026-12-23.
