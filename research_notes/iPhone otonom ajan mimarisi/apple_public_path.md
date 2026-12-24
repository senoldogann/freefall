# Apple public frameworks path: iOS 26 / 27.x personal agent on iPhone 17 Pro Max at zero cost (as of 2026-12-24)

## Q0. Zero-cost baseline: what a free Apple account can sign (affects every answer below)

### Takeaway
"Zero cost" means an Xcode Personal Team: 7-day re-install cycle and no Background GPU, Background Neural Engine, Private Cloud Compute, SiriKit, Network Extension or Side Button capability. HealthKit, HomeKit, App Groups, Background Modes and Increased Memory Limit are available free.

### Cited Findings
- Personal Team: "You can install up to 3 apps per device. Provisioning profiles that enable apps to be installed on a device will expire 7 days from issuance. You'll need to rebuild and reinstall your app to your device after expiration." Also 10 App IDs and 3 devices, expiring after 7 days. — [Apple: compare memberships](https://developer.apple.com/support/compare-memberships/)
- Xcode 27.3's cached capability list gives `validTeamTypes` per capability. `XCODE_FREE_PROGRAM` is **absent** for BACKGROUND_GPU_ACCESS, BACKGROUND_PROCESSING_INFERENCE, FOUNDATION_MODEL_ADAPTER, EXTENDED_VIRTUAL_ADDRESSING, SIDE_BUTTON_INVOCATION, SIRIKIT, NETWORK_EXTENSIONS, PERSONAL_VPN, PUSH_TO_TALK, SUSTAINED_EXECUTION, WEATHERKIT. It is **present** for HEALTHKIT, HOMEKIT, INCREASED_MEMORY_LIMIT, APP_GROUPS. — [local file DVTPortalCachedPortalCapabilities.json](/Applications/Xcode.app/Contents/SharedFrameworks/DVTPortal.framework/Versions/A/Resources/DVTPortalCachedPortalCapabilities.json)
- Apple's public capability table agrees for the rows it lists (Background modes, HealthKit, HomeKit, App Groups free; Siri, Network extensions, Push notifications, Time Sensitive Notifications not free). — [Apple: supported capabilities (iOS)](https://developer.apple.com/help/account/reference/supported-capabilities-ios/)

### Inferences
- A paid membership (USD 99/yr; price not re-checked in this research) is the single switch that unlocks background GPU, background ANE and (with further conditions) PCC.

### Gaps
- Some blogs report Apple rejecting free-team provisioning profiles (error 0xe8008024) for sideloading tools since September 2026 ([example](https://builds.io/blog/technologies/ios-technologies/provisioning-profile-banned-iphone-0xe8008024/)). Low-quality source; not checked for plain Xcode installs.

## Q1. Foundation Models framework: models, limits, PCC, third-party models

### Takeaway
On-device: AFM 3 Core (3B) or AFM 3 Core Advanced (20B sparse), image input, tool calling, guided generation, 4K–8K context, Turkish supported, no daily quota but rate-limited in the background. PCC (32K, reasoning) exists for developers but needs a paid membership, Small Business Program and a managed entitlement, so it is out at zero cost. Any model (MLX, Core AI, Claude, Gemini, own server) can plug into the same API via the `LanguageModel` protocol on iOS 27.

### Cited Findings
**Models and sizes**
- Apple's table: "AFM Core Advanced: 20 billion parameters, 8K tokens context, on-device"; "AFM Core: 3 billion parameters, 4-8K tokens context, on-device"; "AFM Cloud: 32K tokens context, server". "All AFM models are capable of text and image understanding." "Each device has a single on-device AFM." `SystemLanguageModel.variant` (iOS 27) tells which one. — [Detecting available Apple Foundation Models](https://developer.apple.com/documentation/foundationmodels/detecting-available-apple-foundation-models)
- AFM 3 Core Advanced: "this 20-billion-parameter model uses a sparse architecture, activating just 1 to 4 billion parameters at a time depending on the request... unlocked by and optimized for our most capable Apple silicon systems." Weights stay in NAND; experts are swapped into DRAM per prompt. — [Apple ML Research](https://machinelearning.apple.com/research/introducing-third-generation-of-apple-foundation-models)
- Context size sample from WWDC26 session 319: `SystemLanguageModel().contextSize // 4096 on 26.0 // 8192 on 27.0 (newer devices)`; PCC `// 32768`. — [WWDC26 319](https://developer.apple.com/videos/play/wwdc2026/319/). The same session's narration says "The on-device model offers 4k", and a WWDC26 lab write-up also says 4,096 ([third-party notes](https://antongubarenko.substack.com/p/wwdc26-coding-intelligence-machine)). The PCC article says "Context size 4-8K" ([Apple](https://developer.apple.com/documentation/foundationmodels/adding-server-side-intelligence-with-private-cloud-compute)). → Read `contextSize` at runtime.
- Context budget includes "all prompts, instructions, tool definitions and their input and output, generable type schemas, and all of the model's responses". — [Managing the context window](https://developer.apple.com/documentation/foundationmodels/managing-the-context-window)
- On-device model versions: iOS 26.0–26.3, 26.4, and 27.0. — [SystemLanguageModel](https://developer.apple.com/documentation/foundationmodels/systemlanguagemodel)

**Features (26 vs 27)**
- iOS 26: guided generation, snapshot streaming, tool protocol; 26.4 added `contextSize` and `tokenCount(for:)`. iOS 27 adds image input, a rebuilt on-device model "better at logic and tool calling", PCC, the `LanguageModel` protocol, dynamic profiles, system tools (OCR, barcode, Spotlight search), framework open-sourcing. — [WWDC26 241](https://developer.apple.com/videos/play/wwdc2026/241/); [Foundation Models updates](https://developer.apple.com/documentation/Updates/FoundationModels)
- `prewarm(promptPrefix:)` exists on `LanguageModelSession`. — [local SDK swiftinterface](/Applications/Xcode.app/Contents/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk/System/Library/Frameworks/FoundationModels.framework/Modules/FoundationModels.swiftmodule/arm64e-apple-ios.swiftinterface)
- **Custom adapters are gone on iOS 27:** `SystemLanguageModel.Adapter` is marked `deprecated: 26.4, obsoleted: 27.0`, and `init(adapter:)` is `obsoleted: 27.0`. (The `com.apple.developer.foundation-model-adapter` capability still exists in Xcode's list, paid only.) — [local SDK swiftinterface](/Applications/Xcode.app/Contents/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk/System/Library/Frameworks/FoundationModels.framework/Modules/FoundationModels.swiftmodule/arm64e-apple-ios.swiftinterface)
- Spotlight search tool with default config overflows the on-device context window (iOS 27.0 known issue). — [iOS 27 release notes](https://developer.apple.com/documentation/ios-ipados-release-notes/ios-ipados-27-release-notes)

**Languages**
- Apple Intelligence languages with iOS 27 include Turkish (with English, Danish, Dutch, French, German, Italian, Norwegian, Portuguese, Spanish, Swedish, Vietnamese, Chinese, Japanese, Korean). — [Apple Support 121115](https://support.apple.com/en-us/121115)
- Local probe on a Mac (macOS 26.6.2, not iOS 27): `SystemLanguageModel.default.supportedLanguages` contains `tr`. (Own measurement, 2026-12-24.)

**Speed**
- Apple publishes no tokens/s or TTFT for A19 Pro (none found).
- Crowdsourced (third party): Apple's on-device model on iOS 27, iPhone 17 Pro Max: ~72 tok/s, first word 1.6 s (18 iPhones); iPhone 17 Pro: ~74 tok/s, 1.5 s, typical range 63–81. — [Loci](https://askloci.ai/speed/iphone-17-pro/apple-foundation-ios27/) (an older cached search snippet of the same page said 56 tok/s, so the numbers move).

**Rate limiting**
- "This error will only happen if your app is running in the background and exceeds the system defined rate limit." — [GenerationError.rateLimited](https://developer.apple.com/documentation/foundationmodels/languagemodelsession/generationerror/ratelimited(_:)) (iOS 27 name: `LanguageModelError.rateLimited`).
- No numeric rate limit is published.

**Private Cloud Compute**
- "developers in the App Store Small Business Program with fewer than 2 million first-time App Store downloads will be able to use Apple Foundation Models running on Private Cloud Compute (PCC) with no cloud API cost." Requirements: enrolled in Small Business Program, under 2M downloads, "Have the Private Cloud Compute entitlement assigned to their account". "eligible developers can use PCC in their apps distributed on the App Store, and test PCC features via TestFlight or ad hoc distribution." — [Apple: Private Cloud Compute](https://developer.apple.com/private-cloud-compute/)
- Small Business Program requires being "an Account Holder in the Apple Developer Program" and accepting the Paid Apps agreement. — [Small Business Program](https://developer.apple.com/app-store/small-business-program/)
- Entitlement `com.apple.developer.private-cloud-compute` (managed, iOS 27). Without it "your app crashes with a fatal error when you send the model a prompt for the first time." — [entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.private-cloud-compute); [detecting models](https://developer.apple.com/documentation/foundationmodels/detecting-available-apple-foundation-models)
- "Each user gets a daily limit. And users can upgrade to iCloud+ to get higher limits." 32K context, reasoning levels light/moderate/deep, needs network. — [WWDC26 319](https://developer.apple.com/videos/play/wwdc2026/319/)
- "AFM 3 Cloud models in Shortcuts" are available to end users subject to daily limits. — [Apple Support 121115](https://support.apple.com/en-us/121115)

**Third-party models**
- "we're opening up our model abstraction layer to make it possible for nearly any language model to be used with the Foundation Model's framework" via the `LanguageModel` protocol; Apple open-sources `CoreAILanguageModel` and `MLXLanguageModel`; Anthropic and Google publish packages (server models: your own auth and per-token billing). — [WWDC26 241](https://developer.apple.com/videos/play/wwdc2026/241/)

### Inferences
- iPhone 17 Pro Max (12 GB class) very likely runs AFM 3 Core Advanced, but I found no Apple device-to-variant list; `variant` on the device settles it.
- The only free route to PCC on the phone appears to be the Shortcuts app's model action (user-level, daily limit), invoked by handing off to Shortcuts, which takes the foreground.

### Gaps
- Device→variant mapping, A19 Pro official speed, numeric background rate limit: not published.

## Q2. Background execution while ANOTHER app is on screen (most important)

### Takeaway
While another app is frontmost, our app cannot use Metal (GPU) or, since iOS 27, the Neural Engine, except with paid-only entitlements (and background GPU appears not to be offered on iPhone at all). What remains free: CPU (subject to CPU limits), Apple's system model through Foundation Models (rate-limited), and network calls to a remote brain; staying alive needs an audio or location style background mode or a user-started continued-processing task.

### Cited Findings
**GPU**
- "iOS and tvOS restrict a background app's access to the GPU, to guarantee foreground app performance. If a Metal command queue tries to schedule command buffers after the app moves in the background, the system prevents those commands from executing." — [Preparing your Metal app to run in the background](https://developer.apple.com/documentation/metal/preparing-your-metal-app-to-run-in-the-background)
- The runtime error is "Insufficient Permission (to submit GPU work from background) (00000006:kIOGPUCommandBufferCallbackErrorBackgroundExecutionNotPermitted)", widely reported by developers. — [Unity Discussions](https://discussions.unity.com/t/execution-of-the-command-buffer-was-aborted-due-to-an-error-during-execution/335722)
- Exception: `BGContinuedProcessingTask` with `requiredResources = .gpu`. "The system requires your app to have the Background GPU Access entitlement... to use the GPU in the background", and you must "check whether the device supports background GPU use by seeing if supportedResources contains .gpu". — [Performing long-running tasks on iOS and iPadOS](https://developer.apple.com/documentation/backgroundtasks/performing-long-running-tasks-on-ios-and-ipados)
- Header: "Background GPU execution is not supported on all devices." — [BGTaskRequest.h in local SDK](/Applications/Xcode.app/Contents/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk/System/Library/Frameworks/BackgroundTasks.framework/Headers/BGTaskRequest.h)
- iPhone support: developer reports say iPhones return no `.gpu` (forum thread titled "BGContinuedProcessingTask GPU access — no iPhone support?" [816774](https://developer.apple.com/forums/thread/816774), page itself not fetchable by me; [iPhone 16 Pro and M1 iPad Pro](https://github.com/zachhannum/vale/issues/779); [export PR noting iPhone 16 Pro](https://github.com/AtelierSuite/Montage/pull/77)). A search summary also cites one iPhone 17 Pro on iOS 26 with no `.gpu` ([M1K3 PR](https://github.com/Round-Tower/M1K3/pull/617); I could not confirm that line in the PR body).

**Neural Engine (new restriction in iOS 27)**
- "The system now restricts background access to the Neural Engine, similar to GPU usage restrictions." and "Access to the Neural engine when your app is in the background requires the new entitlement: 'com.apple.developer.background-tasks.continued-processing.inference'." — [iOS 27 release notes, Core AI](https://developer.apple.com/documentation/ios-ipados-release-notes/ios-ipados-27-release-notes)
- "The system also requires the entitlement for any Neural Engine access while your app is in the background, regardless of whether it's running a continued background task. You can perform inference with Core AI, Core ML, or Metal Performance Shaders Graph." — [Background Inference entitlement](https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.background-tasks.continued-processing.inference)
- Developer Program teams get it "with no request to Apple" (Xcode 27.2 capability). — [developer PR](https://github.com/1orZero/hex/pull/45). Free accounts cannot (Q0).
- Field practice without it: fall back to CPU when backgrounded ([ozen PR](https://github.com/arbelonson-source/ozen/pull/771)). One developer's bench on iPhone 16 Pro / iOS 27.3 saw what looked like ANE speed in background without the entitlement, marked only "Likely" ([Murmur PR](https://github.com/theaakashb/Murmur/pull/207)).

**CPU**
- Continued tasks "can also use the network and perform intenstive [sic] CPU-based operations". — [Performing long-running tasks](https://developer.apple.com/documentation/backgroundtasks/performing-long-running-tasks-on-ios-and-ipados)
- iOS has a CPU monitor that terminates background apps over limits; Apple's (old, archived) guide shows "Limit 80% ... over 60 seconds". — [Energy Efficiency Guide](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/EnergyGuide-iOS/WorkLessInTheBackground.html)
- A 2026 developer's crash logs: killed for exceeding 48 CPU-seconds in 60 s on iPhone 16; pacing work stopped the kills. — [noop PR](https://github.com/ryanbr/noop/pull/2280)

**Foundation Models in background**
- Allowed, rate-limited (Apple doc quote in Q1).
- WWDC26 lab notes (third-party transcription): "the on-device model can run in the background and in widgets. However, on iOS the request may be rate-limited depending on system conditions... Foreground user activity takes priority." — [lab notes](https://antongubarenko.substack.com/p/wwdc26-machine-learning-and-ai-lab)

**Keep-alive modes and limits**
- Background modes include audio/AirPlay/PiP ("The app plays audible content in the background"), location, VoIP, external accessory, processing; "Use background execution modes sparingly". — [Configuring background execution modes](https://developer.apple.com/documentation/xcode/configuring-background-execution-modes)
- Continued processing: must start in foreground "only in response to someone's action, such as tapping a button"; shows a system Live Activity with progress; user can cancel; system may queue or reject it. — [Performing long-running tasks](https://developer.apple.com/documentation/backgroundtasks/performing-long-running-tasks-on-ios-and-ipados)
- `BGProcessingTask`: "Processing tasks run only when the device is idle. The system terminates any background processing tasks running when the user starts using the device." — [BGProcessingTask](https://developer.apple.com/documentation/backgroundtasks/bgprocessingtask)
- App intents get "up to 30 seconds" in background; `LongRunningIntent` (iOS 27) extends this, with mandatory progress updates. — [LongRunningIntent](https://developer.apple.com/documentation/appintents/longrunningintent)
- Audio: `cannotStartRecording` "usually occurs when an app starts a mixable recording from the background". — [error doc](https://developer.apple.com/documentation/coreaudiotypes/avaudiosession/errorcode/cannotstartrecording). `AudioRecordingIntent`: "you must start a Live Activity when you begin the audio recording... If you don't start a Live Activity, the audio recording stops." — [AudioRecordingIntent](https://developer.apple.com/documentation/appintents/audiorecordingintent)
- Live Activity: active "up to eight hours" (max 12 h on Lock Screen); normally started in foreground, or from background via `LiveActivityIntent` or push-to-start. It is status UI; it does not itself grant run time. — [Displaying live data](https://developer.apple.com/documentation/activitykit/displaying-live-data-with-live-activities)
- VoIP: PushKit requires reporting to CallKit; "If you are unable to support CallKit in your app, you cannot use PushKit". — [PushKit](https://developer.apple.com/documentation/pushkit/responding-to-voip-notifications-from-pushkit)
- PiP for video calls exists for call apps (camera multitasking). — [PiP for video calls](https://developer.apple.com/documentation/avkit/adopting-picture-in-picture-for-video-calls)
- Location updates can keep an app unsuspended. — [Handling location updates in the background](https://developer.apple.com/documentation/corelocation/handling-location-updates-in-the-background)
- Network extensions (packet tunnel) are a paid-only capability (Q0). — [capability list](https://developer.apple.com/help/account/reference/supported-capabilities-ios/)

### Inferences
- MLX/llama.cpp with Metal cannot generate while the agent drives another app on iPhone; CPU-only small models could, within CPU limits and with memory pressure from the foreground app.
- Brain options while another app is on screen: (1) Apple system model (free, no entitlement, rate-limited); (2) remote brain over network (own Mac/server); (3) PCC (entitlement, paid path); (4) own model on CPU; (5) own model on ANE only with a paid account.
- PiP does not grant GPU: nothing in Apple's rule exempts PiP, but I found no explicit Apple sentence about PiP + Metal.
- For personal sideloading, App Review's "intended purpose" rule for background modes is not enforced, so silent audio or location could keep the process alive; this is my inference and untested.

### Gaps
- `supportedResources` on iPhone 17 Pro Max with iOS 27.3: no reliable data. Test on the device.
- No numeric CPU/memory limit for background apps on current iOS; no published throttle for Foundation Models in background.
- Whether the system model's own ANE use is exempt from the background ANE restriction is not stated (it is allowed per the rate-limit docs, so likely runs in a system process).
- Network-extension memory limits not researched with a source.

## Q3. Core AI (iOS 27)

### Takeaway
Core AI is the new public framework for running your own neural networks (including LLMs) on CPU, GPU and ANE; it succeeds Core ML for neural nets and plugs into Foundation Models. It does not escape the background GPU/ANE rules.

### Cited Findings
- "Core AI helps you build, run, and deploy AI models in your app... across the CPU, GPU, and Neural Engine." Models in `.aimodel` format, converted with Core AI PyTorch extensions; `coreai-build` compiles ahead of time; for language models "you can also run the model through Foundation Models"; for decision trees/tabular "see Core ML". — [Core AI](https://developer.apple.com/documentation/coreai)
- iOS 27: large model loading (>1 GB) faster on ANE; ANE memory now "attributed to your app process instead of the system"; background ANE restricted. — [iOS 27 release notes](https://developer.apple.com/documentation/ios-ipados-release-notes/ios-ipados-27-release-notes)
- `CoreAILanguageModel` is open-sourced for use with Foundation Models. — [WWDC26 241](https://developer.apple.com/videos/play/wwdc2026/241/); session: [Meet Core AI](https://developer.apple.com/videos/play/wwdc2026/324/)

### Inferences
- Because ANE memory now counts against the app, large own models on ANE compete with the app's memory limit (free accounts can at least use Increased Memory Limit).

### Gaps
- No Apple-published LLM tokens/s on A19 Pro for Core AI; none researched from third parties.

## Q4. App Intents / Shortcuts / Siri (iOS 27): driving other apps

### Takeaway
No public API lets a third-party app discover or execute another app's App Intents, or run the user's Shortcuts silently, and no iOS agent/MCP API was found. Cross-app orchestration belongs to Siri AI, which is unavailable on iPhone in the EU, is available in Turkish (Türkiye not excluded), and only ChatGPT is a documented third-party extension.

### Cited Findings
- App Intents is for making "your app's actions and data available outside your app" to Siri, Spotlight, Shortcuts, widgets. — [App Intents](https://developer.apple.com/documentation/appintents)
- Running a shortcut from an app is via URL: `shortcuts://run-shortcut?name=[name]&input=[input]&text=[text]`, with x-callback-url for results. — [Shortcuts guide](https://support.apple.com/guide/shortcuts/run-shortcuts-from-a-url-apd624386f42/ios). Opening another app's URL "launches that app... (Launching the app brings the other app to the foreground.)" — [UIApplication.open](https://developer.apple.com/documentation/uikit/uiapplication/open(_:options:completionhandler:))
- Text search of the iOS 27.3 SDK swiftinterfaces for "ModelContextProtocol"/"MCP" returned nothing. — [local SDK](/Applications/Xcode.app/Contents/Developer/Platforms/iPhoneOS.platform/Developer/SDKs/iPhoneOS.sdk)
- Siri AI Developer Preview (27.3): custom tool intents (`@AppIntent(.tool)`), app skills, cross-app requests ("Siri can find custom content from one app, transfer it to another app, and perform an action"); background apps must be mentioned by name. — [Siri AI Developer Preview](https://developer.apple.com/documentation/appintents/siri-ai-developer-preview); [App Intents updates](https://developer.apple.com/documentation/Updates/AppIntents)
- The preview works only for development-signed builds and internal TestFlight; on App Store/external builds "Siri AI understands only actions and content that fit system-defined app schema domains." — [same](https://developer.apple.com/documentation/appintents/siri-ai-developer-preview); [27.3 release notes](https://developer.apple.com/documentation/ios-ipados-release-notes/ios-ipados-27_3-release-notes)
- Siri AI: "Available in Chinese (Traditional), English, French, Japanese, Korean, Norwegian, Portuguese, Spanish, Turkish, and Vietnamese to start." "Not available in China mainland and the European Union" (iOS, iPadOS, watchOS). Beta; server features have daily limits. "Write with Siri" is English only. — [iOS feature availability](https://www.apple.com/ios/feature-availability/)
- EU: "Apple will not be able to ship Siri AI in the European Union with the release of iOS 27... we currently do not have a timeline". "Developers located in the EU will not be able to test or use the new Siri AI features". — [Apple Newsroom](https://www.apple.com/newsroom/2026/06/due-to-dma-siri-ai-delayed-in-eu-for-ios-27-and-ipados-27/)
- Turkish Siri AI arrived with iOS 27.3 (2026-12-14). — [ShiftDelete](https://shiftdelete.net/en/ios-27-3-released-siri-ai-turkish-health-app) (third party)
- Third-party models in Siri: Apple's support page lists a "ChatGPT extension". — [Apple Support 121115](https://support.apple.com/en-us/121115). Claims that Claude/Gemini extensions work are contradictory across low-quality blogs ([one saying none registers](https://andrew.ooo/answers/ios-27-siri-extensions-hidden-claude-chatgpt-gemini-june-2026/)).

### Inferences
- A development-signed personal app is exactly the case where the Siri AI Developer Preview works, so our app's own tools could be Siri-callable (if Siri AI is available in the user's region). Whether the Siri capability/paid account is needed for this was not checked (App Intents itself needs no SiriKit entitlement as far as I know).
- Silent cross-app actions can only be done by the user's Shortcuts automations or by Siri, not by our app calling them.

### Gaps
- No developer documentation found for a third-party "Siri extension" API.
- Whether a shortcut can be triggered with no visible app switch by any public means from our app: none found.
- Whether personal automations can be triggered by something our app does (e.g. a notification or message) was not researched.

## Q5. Direct tool access without UI

### Takeaway
After one-time permission, calendar/reminders, contacts, health (write), photos (read/add), alarms, local notifications, chosen folders and network APIs can run without the screen. Sending messages/mail, placing calls, opening other apps and deleting photos need a user tap or the foreground.

### Cited Findings
- EventKit: write-only or full access for events; full access for reminders; no read-only. Full access allows create, view, edit, delete. — [Accessing the event store](https://developer.apple.com/documentation/eventkit/accessing-the-event-store)
- Contacts: one-time prompt, "limited or full access"; full access allows create/fetch/edit/delete. — [Accessing the contact store](https://developer.apple.com/documentation/contacts/accessing-the-contact-store)
- HealthKit: store is encrypted when locked, so "your app may not be able to read data from the store when it runs in the background. However, your app can still write". — [Protecting user privacy](https://developer.apple.com/documentation/healthkit/protecting-user-privacy)
- AlarmKit: after authorization, schedules alarms/timers that override "both a device's focus and silent mode, if necessary". — [Scheduling an alarm](https://developer.apple.com/documentation/alarmkit/scheduling-an-alarm-with-alarmkit)
- Notifications need one-time permission. — [Asking permission](https://developer.apple.com/documentation/usernotifications/asking-permission-to-use-notifications)
- Files: user picks a folder once; app gets recursive read/write and can save a security-scoped bookmark. — [Providing access to directories](https://developer.apple.com/documentation/uikit/providing-access-to-directories)
- Photos: "For each call to performChanges... Photos shows an alert asking the user for permission to edit the contents of the photo library." — [Requesting changes to the photo library](https://developer.apple.com/documentation/photokit/requesting-changes-to-the-photo-library); limited-library mode exists ([doc](https://developer.apple.com/documentation/photokit/delivering-an-enhanced-privacy-experience-in-your-photos-app)).
- SMS/iMessage: system compose sheet only, "present it for a person's approval". — [MFMessageComposeViewController](https://developer.apple.com/documentation/messageui/mfmessagecomposeviewcontroller). Mail: same compose pattern, "the person can edit your initial values before sending". — [MFMailComposeViewController](https://developer.apple.com/documentation/messageui/mfmailcomposeviewcontroller)
- Phone: native apps opening `tel:` get an alert requiring confirmation (iOS 10.3+). — [Apple URL Scheme Reference](https://developer.apple.com/library/archive/featuredarticles/iPhoneURLScheme_Reference/PhoneLinks/PhoneLinks.html)
- MapKit: `MKLocalSearch` searches in-app; `openInMaps` opens the Maps app. — [MKLocalSearch](https://developer.apple.com/documentation/mapkit/mklocalsearch); [openInMaps](https://developer.apple.com/documentation/mapkit/mkmapitem/openinmaps(launchoptions:))
- MusicKit: permission via `MusicAuthorization`, playback depends on subscription capabilities. — [MusicKit](https://developer.apple.com/documentation/musickit)
- HomeKit: capability is free-team signable (Q0); framework "coordinate and control home automation accessories". — [HomeKit](https://developer.apple.com/documentation/homekit)

### Inferences
- PhotoKit: reading and (per common iOS behaviour) adding new assets do not alert, while edit/delete of existing assets do; the doc sentence quoted above is broader, so verify on device.
- Email can be sent silently only by calling a mail provider's API or SMTP directly over the network (not Apple Mail); that is outside Apple frameworks.
- Opening apps/URL schemes from the background does nothing (DTS statement as summarised by search of [developer forums](https://developer.apple.com/forums/thread/773342); not fetched directly).

### Gaps
- HomeKit background behaviour, MusicKit background queue control, and MapKit throttling: not verified.

## Q6. Hands-free entry and speech

### Takeaway
Entry points exist without any wake-word API: Action button / Control Center / Lock Screen controls, Back Tap (runs a shortcut), Vocal Shortcuts (custom phrase, on device), "Siri" + App Shortcut. A custom always-listening wake word means keeping our own recording session alive. For Turkish STT, `DictationTranscriber` supports tr-TR; `SpeechTranscriber` did not on macOS 26.6.

### Cited Findings
- "A control allows your app to execute an action... from Control Center, the Lock Screen, or by using the Action button." — [Creating controls](https://developer.apple.com/documentation/widgetkit/creating-controls-to-perform-actions-across-the-system)
- Back Tap and Vocal Shortcuts are listed iPhone accessibility features. — [iPhone User Guide](https://support.apple.com/guide/iphone/iph23dcf4a5a/ios). Vocal Shortcuts: custom phrase, no "Siri" needed, processed on device, can run a Shortcuts shortcut (since iOS 18). — [search-surfaced guide](https://ios.gadgethacks.com/how-to/unlock-power-vocal-shortcuts-iphone-for-custom-voice-commands-without-saying-siri-0385638/) (third party)
- `DictationTranscriber` uses the system dictation models. — [DictationTranscriber](https://developer.apple.com/documentation/speech/dictationtranscriber). `SpeechTranscriber` locales are a runtime list (`supportedLocales`). — [SpeechTranscriber](https://developer.apple.com/documentation/speech/speechtranscriber)
- Own probe, macOS 26.6.2 (2026-12-24): `SpeechTranscriber.supportedLocales` = 30 locales (de, en, es, fr, it, ja, ko, pt, yue, zh), **no tr**; `DictationTranscriber.supportedLocales` = 54, includes **tr-TR**.

### Inferences
- iOS 26/27 iPhone lists may differ from macOS 26.6; check `supportedLocales` on the phone.
- Status can be shown in Live Activity/Dynamic Island (8 h limit).

### Gaps
- No Apple latency figure for SpeechAnalyzer/SpeechTranscriber; no reliable iOS 27 Turkish change found for SpeechTranscriber.
- Vocal Shortcuts Turkish support: not found.
- No third-party wake-word API found; background always-on mic feasibility/battery not tested.

## Q7. DMA (EU) and Japan openings

### Takeaway
Japan: third-party voice apps can be put on the side button (entitlement, Japan Apple Account and physical presence; paid account). EU: no comparable public iOS entitlement found; instead Apple withholds Siri AI there. Neither gives background GPU/ANE or cross-app control.

### Cited Findings
- "Functionality provided by the activate schema API in App Intents is only available on iPhone in Japan and requires the Side Button Access entitlement... For a production device, the country or region of your Apple Account must be set to Japan, and you must physically be located in Japan." The intent runs with `supportedModes = .foreground` and should start an audio session. — [Launching your voice-based conversational app from the side button](https://developer.apple.com/documentation/appintents/launching-your-voice-based-conversational-app-from-the-side-button-of-iphone)
- Side Button Access is a paid-team capability (`com.apple.developer.side-button-access.allow`). — [capability list](/Applications/Xcode.app/Contents/SharedFrameworks/DVTPortal.framework/Versions/A/Resources/DVTPortalCachedPortalCapabilities.json)
- EU: Apple says regulators' reading of the DMA would require giving "any virtual assistant direct access to users' private data — and the ability to directly control other installed applications"; Apple proposed a "Trusted System Agent" and says the Commission rejected it. No EU timeline. — [Apple Newsroom](https://www.apple.com/newsroom/2026/06/due-to-dma-siri-ai-delayed-in-eu-for-ios-27-and-ipados-27/)

### Inferences
- For a user outside Japan none of the side-button rules help; the Action button control is the equivalent.

### Gaps
- No December 2026 European Commission action found. Reports of an EU "default assistant" setting are unconfirmed.
- Other EU DMA interoperability items (accessory-related background features) were not researched.
