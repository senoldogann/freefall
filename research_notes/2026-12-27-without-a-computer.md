# No computer at all, and for others than the owner (2026-12-27)

The owner's wish: install it, set it up and use it with nothing but an iPhone, in English too, on phones that are named. What is known and what is not.

## What needs a computer today, and what would take its place

| Today on the Mac | In its place | How sure |
|---|---|---|
| Installing the app, signed for development | TestFlight: up to 10,000 external testers, the first build goes through App Review (developer.apple.com/testflight) | Mobile Dive does it with the same kind of access to the phone (its README and TestFlight link) |
| Introducing the Mac to the phone | The app introduces itself: it plays the computer over Bonjour, the owner approves under Developer Mode (Mobile Dive, `iOS/App/SelfPair.swift`, `iOS/Native/Pair.rs`) | Seen by them; the responder is in the library we use (idevice, `remote_pairing/responder.rs`). Not tried by us |
| Developer Mode, which Xcode makes visible | It may appear while an app waits to be paired | **Unproved** for a phone that never saw a Mac: Mobile Dive says so itself (`Docs/Investigations.md`, "Still unverified") |
| Apple's developer image, put there by Xcode | The app fetches it, Apple signs it for this phone over HTTPS (`iOS/Native/Image.rs`) | Seen by them on one iPhone 18 Pro |
| Reading and pressing | Through the app's own tunnel | Ours, proved on the phone 2026-12-26 (PLAN, N1) |
| Agent, habits, memory, plans, jobs | The same Rust code on the phone: `route/` already compiles the whole crate `mac/` for iOS | Compiles; whether it lives within the memory and the sleep of iOS is not measured |
| Thinking, with the Claude plan on the Mac | Claude directly from the phone with a key or credits (N2, built, never tried with a real key), another provider with a key, later Apple's own model for what is simple | The plan's sign-in is not copied into the app. So somebody pays for the thinking, and who that is has to be decided |

The order that costs the least if something fails: first what could end it all (a phone that never saw a Mac; the review for TestFlight), then the brain on the
phone, then the rest.

## The brain on the phone: where it may live (researched for steps c and d, nothing tried yet)

- **In the app, not in the packet tunnel.** Apple's technote rules out hosting other work in a tunnel provider
  (developer.apple.com/documentation/technotes/tn3120-expected-use-cases-for-network-extension-packet-tunnel-providers), and one developer
  of Apple named 50 MiB as its limit on iOS 15 and 16 (developer.apple.com/forums/thread/73148). That is no promise for iOS 27.
- **What he starts is finished, what is suspended goes on later.** A suspended app runs nothing. `BGContinuedProcessingTask` (iOS 26) lets a
  task that he started go on, visibly, with progress and a way to stop it; `BGProcessingTask` runs when iOS likes, so it is no clock
  (developer.apple.com/videos/play/wwdc2025/227). A planned job can therefore remind him at its time, but nothing found promises that it
  runs then on a phone without a Mac. Freefall's own tunnel stays open on a locked phone (measured 2026-12-26); whether that is enough to
  wake the app is the question of the first trial.
- **What is there already helps.** The ledger of jobs writes down what cannot be undone before it is done, so a job that iOS ends in the
  middle is not repeated. Of the service, only the parts that look for the phone and watch the sign-in on the Mac have no use there.
- **Keys and memory** lie in the Keychain and in protected files of this phone alone. While it is locked they may not be readable: then work
  waits, nothing is made anew and nothing is weakened.

Two trials decide, both on the real phone with made-up data: (1) a visible job of three steps, the phone locked for 5 to 10 min in the
middle: finished once, or honestly stopped and gone on with, never twice. (2) An hour of ordinary use with the memory of app and tunnel
written down, and after a lock and an end by iOS everything still there.

## Would Apple let it through (step b, researched 2026-12-27)

| Way | What Apple writes | What is there | Our chance |
|---|---|---|---|
| TestFlight, external | The first build of a version is reviewed; 10,000 testers, 90 days for each build (developer.apple.com/help/app-store-connect/test-a-beta-version). It should be meant for the public later and keep the guidelines (2.2) | Mobile Dive stands there for everybody and says openly that it "turns spoken instructions into taps, swipes and typing across your iPhone", with Developer Mode, pairing on the phone and a local VPN (testflight.apple.com/join/v1aUvTQM, read 2026-12-27) | Possible: one app of our kind is there. How it got through is not known, and it can be taken away |
| App Store | Only public interfaces, for what they are meant (2.5.1); a VPN only by an organization (5.4) | Nobody found who controls other apps on the phone itself. The developer of StikDebug reported being taken down (2025-12-18, his own words) | None, as Freefall works today |
| Another store in the EU | Apple notarizes it, and 2.5.1 holds there, too (marked so in the guidelines) | AltStore PAL and others exist | Small: the same rule |
| Our own website in the EU | Only for organizations that fulfil one of several conditions, such as a million installations a year (developer.apple.com/support/web-distribution-eu) | | None |

So TestFlight is the only way that has been seen to work, and it is no foundation for a product that people pay for: a build ends after 90 days and Apple may
change its mind. The page of Mobile Dive also says that somebody without Developer Mode "may need Xcode to enable it", which is question (a) above and still open.

### Checklist before a TestFlight submission (source audit, 2026-12-27)

In short: by the letter of Apple's rules the heart of Freefall, reading and pressing other apps through its own tunnel, has no place in a build that is handed
in (rows on the route below, 2.5.1 and TN3120). One app that does the same stands in TestFlight all the same. So the try is a question to Apple with everything
said openly, and nothing may depend on a yes. What helps the owner in any case comes first: pages that say honestly what does not work without the Mac, and a
choice of what is sent to whoever thinks.

Source: main `ba6f37ed826c619cb0eb9a882189d718b8961760`. No signed archive, real phone, provider calls or submission were
examined. This inventory is not confirmation from Apple. TestFlight is a beta for eventual public distribution, not an
exception to the [Review Guidelines](https://developer.apple.com/app-store/review/guidelines/) (2.2); earlier acceptance of another app
does not establish that this app complies. Stop if the supported build no longer serves its purpose. Nothing is hidden from review.

**1. Source and release inputs.** Check actual compiled targets, not just imports. We enumerated the tracked files in
`ios/ route/ tailnet/ voice/` using `git ls-files` (1,009 tracked paths; 479 source/configuration files after filtering Swift, Rust, Go, C/ObjC, Metal, headers,
module maps, plist, entitlements, TOML and YAML; includes tests and design tools).
Read the generated-project inputs, conditional compilation, dynamic framework/class/selector lookup categories,
notification declarations, widget options, entitlement files, native link settings and lockfiles. A repeatable first pass:
`git ls-files 'ios/**' 'route/**' 'tailnet/**' 'voice/**'`, inspect the files and target conditions in
`ios/project.yml`; use `rg -l 'NSSelectorFromString|NSClassFromString|Selector\(|dlopen\(|dlsym\(|CFNotificationCenter|#if DEBUG'`
on source only to locate candidates for comparison with the public SDK/docs, then examine each match in context.
Do not infer that a DEBUG-only caller excludes an unguarded helper from the submitted binary.

| Source (line at the stated commit) | Current purpose / what is lost if removed | Build / action |
|---|---|---|
| `ios/App/Visitor.swift:91–108` | Undocumented foreground navigation returns to a previous app automatically. | Unguarded app source; remove unsupported automatic return. |
| `ios/App/Visits.swift:66–73` | Undocumented contact-number normalization. | Unguarded; use documented data or ask for ambiguous input, no automatic guessed number. |
| `ios/App/LockState.swift:3–18`, `Assistant.swift:143–149` | Undocumented lock diagnostic; losing it removes that diagnostic, not owner consent. | Unguarded; use documented protected-data status for storage only, never infer immediate lock/authority from it. |
| `ios/Looks/Sources/Looks/Island/Turning.swift:17–31,41–60` | Undocumented widget animation. | Unguarded shared Looks; app and widget can include it. Remove; use static/documented rendering. |
| `ios/App/StayingAlert.swift:4–24`, `Island.swift:52–76` | Undeclared Island alert behavior. | Helper unguarded, caller DEBUG; remove unsupported source from distributed target, confirm archive. |
| `ios/App/Volume.swift:5–26`, `Hands.swift:280–283` | Hidden system volume control relies on implementation internals. | Unguarded; remove automated global-volume manipulation, retain visible public control/readout as supported. |
| `ios/App/FreefallApp.swift:65–97` and DEBUG helpers in App | Rehearsal/test entry points; no loss for ordinary use. | DEBUG ingress; verify no hidden/debug-only behavior in signed release, not just invisible UI. |
| `ios/Route/RouteProvider.swift:7–16,34–58,96–132`; `route/Cargo.toml:8–20` | Extension includes device work beyond networking. Unsupported purpose, not approval from use of a public framework. | Production native dependency. Remove non-network/developer-only functionality from distributable build unless Apple establishes a supported route; if core purpose cannot remain, stop. |
| `ios/Capture/Capture.swift:6–12,34–45`, `ios/Camera/CameraPressIntent.swift:3–13` | Camera experience used as a voice launcher, not a camera. | Included capture extension; remove that feature/camera permission, keep ordinary user-started voice. |
| `ios/App/Mouth.swift:5,41–45`, `Assistant.swift:338–344,693–699,919–922` | Non-audible audio keeps work running. | Unguarded app source; remove this background keepalive, retain real recording and audible replies. |

The app's own change notifications (`ios/App/OwnWay.swift:40–54`, `ios/Route/RouteProvider.swift:123–130`) and
public VPN status notification are not evidence of a private system notification; keep only appropriate network status.
The unsupported lock diagnostic is separately listed above. No first-party private framework import was established by this pass;
private contract use is broader than linking a framework.
The app and extensions link shared Swift packages and native code: `ios/project.yml:20–81,123–167`,
`voice/Cargo.toml:8–35`, `route/Cargo.toml:8–20`, `tailnet/go.mod:5–9`. Route also links the Mac crate.
Check locked transitive dependencies, generated Release flags, linked libraries, SDK declarations, archive resources and
entitlements for all actual shipping executables (including widget/capture/route). No source-only claim of complete detection.
[Review 2.5.1–2.5.2](https://developer.apple.com/app-store/review/guidelines/#software-requirements) require public interfaces used
as intended and sandboxed app behavior; 2.5.19 and 2.3.1 reject hidden or undocumented functionality. Remove unsupported code,
not disguise it, and disclose the resulting actual functionality.

**2. Capabilities and background use.** `ios/Route/Route.entitlements:5–8` is the tracked entitlement file;
the main one is generated by `ios/project.yml:30–34`. Automatic signing is not evidence of Apple's distribution approval.

| Declaration | What to verify or remove |
|---|---|
| WeatherKit, main app (30–34); `Hands.swift:244–263` | Public capability/service must be enabled for App ID; verify signed build, forecast, error and required attribution ([account docs](https://developer.apple.com/help/account/services/weatherkit/), [WeatherKit](https://developer.apple.com/weatherkit/)). |
| Network Extension, app and route (30–34,146–159) | Provisioning and appropriate capability; only legitimate network traffic fits [TN3120](https://developer.apple.com/documentation/technotes/tn3120-expected-use-cases-for-network-extension-packet-tunnel-providers). Review 5.4 requires organization enrollment if offering VPN service, clear pre-use disclosure, privacy restrictions and applicable licenses. Resolve applicability with Apple; no entitlement proves unrelated device access is approved. |
| Audio/location background modes and Live Activities (48–49) | Not entitlements. Real user-started audio with consent/indication and [AudioRecordingIntent](https://developer.apple.com/documentation/appintents/audiorecordingintent) visible activity; remove non-audible keepalive. `Places.swift:25–39,92–114` uses bounded location requests; justify specific background need or remove background location, keep foreground permission. [2.5.4,2.5.14](https://developer.apple.com/app-store/review/guidelines/#software-requirements), [location](https://developer.apple.com/documentation/corelocation/handling-location-updates-in-the-background). |
| WidgetKit and capture (119,123–140) | Real widget/status is supported; no promise of extra background time. [LockedCameraCapture](https://developer.apple.com/documentation/lockedcameracapture/creating-a-camera-experience-for-the-lock-screen) is for camera capture, not a voice launch substitute. |
| Optional side-button overlay (`ios/side-button.yml:1–11`, project 67–69) | Default OFF; overlay is not inherently DEBUG-only. [Apple documents](https://developer.apple.com/documentation/appintents/launching-your-voice-based-conversational-app-from-the-side-button-of-iphone) entitlement and regional eligibility; omit if unsupported. |
| Permission strings (50–58, capture target, route 156–159) | Microphone, camera, speech, AlarmKit, calendar/reminder, contacts, Face ID, location and local network are distinct purposes. Each must match actual use, request only needed scope, and respect denial. Remove unnecessary requests. No App Groups, push or iCloud capability declared in this project. |

**3. Privacy manifests and actual data.** `git ls-files '*.xcprivacy'` is empty. Apple's
[required reasons list](https://developer.apple.com/documentation/bundleresources/app-privacy-configuration/nsprivacyaccessedapitypes/nsprivacyaccessedapitype),
[manifest rules](https://developer.apple.com/documentation/bundleresources/privacy-manifest-files) and
[third-party SDK requirements](https://developer.apple.com/support/third-party-SDK-requirements/) apply to actual built bundles/libraries.
These are candidate reasons, not declarations of established compliance:

| Category and source | Candidate / work |
|---|---|
| UserDefaults, app `Wardrobe.swift:10–21`, `Hands.swift:127–128`, many SwiftUI preferences; route `Known.swift:14–18` | CA92.1 for own target preferences only, inspect each use and target. |
| Disk space, `Hands.swift:298–300` (native result returned via `Assistant.swift:828–847`) | 85F4.1 restricts data to local display, with a specific consented same-user local-network display exception. No general model/Internet sharing basis. Constrain and prove permitted use, remove it, or request a new approved reason. |
| Boot time / file metadata / active keyboards | No direct listed first-party API found in scanned shipping source. Duration uses of Swift/Rust clocks are not themselves a listed symbol; inspect actual implementation/dependencies. If covered, 35F9.1 for elapsed app time (not raw boot time off-device), C617.1 for metadata within app container only where applicable. No reason without evidence. |

Inspect each of the four executable bundles, packages and linked Rust/Go dependencies; generate Xcode privacy report from
signed Release archive, add correct manifest resources and verify the actual contents. Widgets/Capture cannot be declared clean
until their linked code is checked. Update App Store Connect and privacy policy with actual collection, destinations and uses.
[Apple App Privacy Details](https://developer.apple.com/app-store/app-privacy-details/) distinguishes collection from access needed
only for a real-time request; verify provider, relay, analytics and partner retention/usage rather than assuming it.
Use the separate `2026-12-27-what-leaves-the-phone.md` data flow inventory, not private records. Candidates include transcripts,
visible content/images, selected contacts/calendar/reminders, location and queries, memory, action/verification/learning context,
device/connection metadata and diagnostics; local microphone processing does not prove Audio Data is uploaded. Provider
credentials are provisioned to the paired Mac; disclose destinations, not credentials. The selected providers/relay retention,
tracking and legal terms are unverified. A privacy label does not replace explicit transfer permission.

**4. Consent.** [5.1.1–5.1.2(i)](https://developer.apple.com/app-store/review/guidelines/#data-use-and-sharing) require readable
privacy information and explicit permission before sharing personal data, including with another AI. Provider selection
(`BrainPage.swift:49–69,87–99`) and action trust (`TrustPage.swift:5–39`) are not transfer consent.
Add accessible privacy page and a just-in-time opt-in identifying actual recipient(s), data categories, purpose and phone→Mac→model
path; distinguish capture/recording indication, image sharing and optional learning. Offer no and keep local requests available.
Enforce at each actual outgoing boundary including early thinking, later requests, judge, retry, fallback, handover and learning.
New recipient or revoked/absent permission: no external send. Proof with synthetic content: zero sends before consent/after withdrawal,
and only the chosen data to the chosen test recipient on yes. No live model or user content needed for that test.

**5. No Mac (source-only page checklist).** Distinguish cold never-synced, last-seen read-only and currently connected; no false success.
The native app has a home without a Mac, not an existing complete standalone setup. Unqualified Swift files below are under `ios/App/`; `Looks/Pages/` abbreviates
`ios/Looks/Sources/Looks/Pages/`, and `Shared/` and `Widgets/` are relative to `ios/`.

| Page | Current evidence / needed proof |
|---|---|
| Home, text, voice | `FreefallApp.swift:15–45`, `HomeView.swift:54–111`, `Assistant.swift:338–345,663–741`: local known commands, dismissible disconnected notice, non-local work waits/fails. Show only actually supported suggestions; test typed answer, unsupported request, cancel, retry and bounded failure. |
| Past requests | `PastPage.swift:12–30`, `Assistant.swift:953–998`: local history/retry/remove; retry not proof Mac is present. Verify reopen and correct status. |
| Plans and current work | `SettingsView.swift:157–168`, `LastSeen.swift:3–10`, `Assistant.swift:336,756–758`: remote plan state/cached rows. Make unavailable state honest, use read-only cache, verify mutations require live acknowledgement; distinguish no current job from a lost connection. |
| Memory | `MemoryView.swift:95–112`, `Looks/Pages/Memory/MemoryScreen.swift:34–40,114–118`: cached read-only vs not available. Verify no offline edits and reconnect refresh. |
| Alarms / permissions | `SettingsView.swift:103–120,137–154,196–201`: local AlarmKit/OS permission state. Distinguish zero alarms from read error; test denial and allowed local operation with fixtures. |
| Appearance / voice | `AppearanceView.swift:6–73`, `VoicePage.swift:6–36`, `Voice.swift:21–32`: local preferences; downloadable speech/voice assets not guaranteed on fresh install. Verify unavailable resource and preference persistence. |
| Buttons / widget / shortcut | `ButtonsPage.swift:13–35`, `Shared/Intents.swift:9–27`, `Widgets/FreefallWidgets.swift:16–34`: instructions and user-started local entry controls; initiating listening isn't completing a job. Verify permission refusal, failure and correct foreground/recording indication for supported controls. |
| Trust | `TrustPage.swift:13–56`, `Assistant.swift:703–711`: local choice and existing owner authentication; resync only on actual connection. Verify cancellation, no automatic change, separate disclosure. |
| Brain / provider pages | `BrainPage.swift:49–99`, `Looks/Pages/Brain/BrainScreen.swift:10–40`, `Looks/Pages/Brain/ProviderScreen.swift:18–62`: remote controls read-only without Mac; verify cached busy state ends or explains missing provider, no credential/model calls. |
| Outside / network | `OutsidePage.swift:55–83`, `Looks/Pages/Outside/OutsideScreen.swift:17–88`: network and Mac availability are separate. Verify disconnected/denied/timeout state and supported local work without network. |
| Settings root and information | `SettingsView.swift:22–69`: ten destinations, no distinct AI privacy page. Open each from fresh and cached offline fixtures; accessible return/empty/denied state, no indefinite waiting. |

Existing `ios/Tests/WithoutMacTests.swift:18–45` exercises typed clock, unavailable microphone and generic file round-trip,
not this complete navigation/connection matrix. Run safe fixture simulator tests then real never-Mac phone for supported paths.

**6. Sequence and proof.** First improve useful everyday behavior even if there is no TestFlight:
- [ ] No-Mac pages, cold/cached distinction, honest local/remote results and permission errors. Pass all fixture tests above.
- [ ] Data-sharing choice, recording indication, privacy notice and minimum data. Pass synthetic no-send tests incl. early thought/retry.
- [ ] Correct manifest(s), purpose strings and data labels; verify each actual target and provider terms. Generate and review archive report.
- [ ] Remove unsupported interfaces, non-network tunnel work, camera launcher and background keepalive from distributed product;
  verify real legitimate functionality, review all compiled Release dependencies, entitlements and actual archive. No hidden alternate behavior.
- [ ] With gates 6a and earlier Now items complete, test clean signed build on eligible phone and prepare accurate metadata, reviewer
  information and supported workflow. [2.1,2.3](https://developer.apple.com/app-store/review/guidelines/) require working and accurately
  described content. Submit only if true; [external beta review](https://developer.apple.com/help/app-store-connect/test-a-beta-version/invite-external-testers/)
  decides whether it may be tested. No guarantee of acceptance or permanent use; don't claim a date or cost until confirmed.

## For others

- **English.** Some 2,200 texts in the app and the service are Turkish, the parser (`ios/Reflex`) understands Turkish only, and names of buttons are known in Turkish,
  English and Finnish. Three parts: what the app shows and says; what the phone understands by itself; words that decide about consent, which need cases of their own.
- **Setup.** One page for each step, each with the way out when it fails. Failures of the way in name their step since #78.
- **Phones.** iOS 27 or later, because the app is built for 27.0. Only an iPhone 17 Pro Max was ever tried by us, Mobile Dive names an iPhone 18 Pro and a 17 Pro. A list
  comes from trying, with three numbers for each: the way in, a page read, the memory.
- **App Store.** Not to be expected: the app uses interfaces for developers. This is an inference, nobody was found who tried.
- **Safety.** What is right for one owner is not enough for strangers: a look from outside at consent, the locked phone and what is sent to whom, before anybody else installs it.
- **The name.** Another voice agent with the same name has far more than 40,000 stars. Before it is offered to others it needs a name of its own.
