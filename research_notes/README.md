# Research notes

These 60 notes hold the sources behind Freefall's decisions: Apple documentation, disassembled system binaries, open-source code, and measurements on the owner's iPhone and Mac. Dead ends and reverted ideas stay here so nobody builds them twice. Notes are grouped by subject, newest first within each group, and later corrections are noted where an earlier claim was overturned. Paths that begin with `scratch/` were tries of the moment and were not kept.

## Reaching the phone without a computer

| Note | Finding |
|---|---|
| [What the Mac knows comes to the phone](2026-12-29-takes-it-along.md) (2026-12-29) | Habits, facts and maps move to the phone in 16 KB chunks over the sealed line and merge with HMAC digests for forgotten items (tested across 300 synthetic 28-day stories; not tried on a phone). |
| [No computer at all: what is new](2026-12-28-no-computer-news.md) (2026-12-28) | On-phone Bonjour pairing appears in Developer Mode within 1 s, a passcode change invalidates the pairing file, and LocalDevVPN and Swipterm were removed from the App Store in December 2026. |
| [From the iOS 27.2 beta to iOS 27.3.1](2026-12-28-to-ios-27.3.1.md) (2026-12-28) | iOS 27.3.1 (24C101) patches an exploited MobileBackup bug before the beta expires in January; updating removes the developer disk image and has no public reports yet for on-phone tunnels. |
| [Minutes of work behind other apps](2026-12-28-awake-behind-other-apps.md) (2026-12-28) | `BGContinuedProcessingTask` is iOS's intended path for multi-minute background work (reports range from 6 to 45 minutes with no guarantee), while the tunnel is limited to ~50 MB and silent audio risks review rejection. |
| [The agent inside the app: the first slice](2026-12-28-agent-in-the-app.md) (2026-12-28) | Linking the agent with voice into one library using `-hidden-lfreefall_engine` grows the debug dylib from 31.7 MB to 35.4 MB (0.3 MB in release) and keeps first voice samples at 17.1 ms vs 17.3 ms on Mac. |
| [No computer at all, and for others than the owner](2026-12-27-without-a-computer.md) (2026-12-27) | TestFlight is the only route seen carrying a developer-service iPhone agent (90-day builds, up to 10,000 testers); a source audit lists 10 private or unsupported hooks to remove before submission. |
| [The brain on the phone (design)](2026-12-27-phone-brain-design.md) (2026-12-27) | Running the agent in the app over `BridgeDevice` and the existing tunnel avoids extra internet round trips (61–208 ms per page read) and keeps the durable job ledger; not yet tried on the phone. |
| [Going to iOS 27.3.1, and "Hey ajan" in one breath](2026-12-26-update-and-wake.md) (2026-12-26) | iOS 27.3 has "Connection reset by peer" reports on self-pairing tunnels, and every Apple wake route loses words spoken in the same breath, so one-breath wake needs an always-open microphone. |
| [The phone reads and presses by itself](2026-12-26-own-way.md) (2026-12-26) | Measured on the phone on mobile data alone: 10 of 10 requests finished in 0.69 s median (62 ms median page read, 3–4 MB tunnel memory), after fixing a 50 MB autorelease leak in the packet tunnel. |
| [Controlling the phone without a Mac](2026-12-25-without-mac.md) (2026-12-25) | Since iOS 26.4 `lockdownd` drops VPN clients, so on-phone control uses RemotePairing over a packet tunnel to `10.7.0.1` (50 MB cap); Tailscale Funnel was later dropped for `tsnet` in [The phone reads and presses by itself](2026-12-26-own-way.md). |
| [How long iOS keeps an idle tunnel open](2026-12-25-tunnel-life.md) (2026-12-25) | In iOS 27.2 code, `RemotePairingDevice` sends keepalives after 10 s idle (every 5 s, 3 tries) and drops the tunnel after 25 s without a network, not from being idle; not timed on the phone. |
| [iOS control layer without jailbreak](2026-12-24-ios-control-layer.md) (2026-12-24) | On iOS 27, CoreDevice services over a loopback VPN capture screens, tap, type and read the accessibility tree without XCTest (~280 ms median taps in iCTRL); its claim that the DDI unmounts on reboot was overturned for iOS 26.4+ in [Controlling the phone without a Mac](2026-12-25-without-mac.md). |

## Speed and the hands

| Note | Finding |
|---|---|
| [What else could be done](2026-12-29-what-else.md) (2026-12-29) | Across 17 logged long requests (878 s total), refused steps cost at most 14 % and simple thoughts 13 %, leaving no 10x speedup for new requests beyond learned ways (56 vs 123 thoughts). |
| [Faster hands, and a visual touch frame](2026-12-29-faster-hands.md) (2026-12-29) | Measured on the phone: keyboard settle dropped from 250 ms to 100 ms (ready in 30 ms, 6 of 6), while HID touch (271 vs 273 ms) and Reduce Motion (471 vs 475 ms) saved nothing; the touch frame worked at 5 ms overhead and was removed at his wish. |
| [The second 10x hunt](2026-12-27-10x-hunt.md) (2026-12-27) | No 10x speedup holds for every request; bench wins came from batching away-from-home commands (switch 2.59 → 1.58 s) and optimizing contact matching (100 contacts 11 → 0.3 ms), while 20+ ideas brought little or broke safety. |
| [Questions for the internet in half the time](2026-12-26-web.md) (2026-12-26) | Asking Claude's search tool for one Turkish sentence and reading it directly cut 28 web questions from 9.9 s to 4.0 s median; starting public searches beside the main thought gave 3.1–4.0 s on the phone. |
| [The accessibility trees nobody asked for](2026-12-25-trees.md) (2026-12-25) | Stopping `axauditd`'s unsolicited screen dumps on the phone cut 10 s hangs from 8/72 to 0/72, battery-page median from 10,079 ms to 147 ms, and unsolicited traffic from 16,047 KB to 358 KB. |
| [Where the Mac is faster than iOS allows](2026-12-25-too-fast.md) (2026-12-25) | Measured on the phone: waiting 750 ms after leaving an edited note stopped lost pastes (8 notes in a row at 2.1 s each), and killing `axauditd` only when the foreground app changed cut hang recovery from 17 s to 1.65 s. |
| [The first 10x hunt](2026-12-25-10x-hunt.md) (2026-12-25) | Measured on the phone: a fresh `AVAudioEngine` per talk halved first-audio delay (1.16 → 0.61 s) and stopping idle redraws cut CPU from 1,264 ms to 34 ms in 8 s; its claim that iOS omits off-screen elements was reopened in [The second 10x hunt](2026-12-27-10x-hunt.md). |
| [The pages and switches of the Settings app](2026-12-25-settings.md) (2026-12-25) | Extracted 536 Settings URLs from iOS 27.2 binaries; 86 of 95 pages opened right on the first try on the phone (0.26 s from last word to Battery Health over Wi-Fi). |
| [Techniques that make a phone GUI agent fast and reliable](2026-12-24-agent-speed.md) (2026-12-24) | Literature survey of 18 techniques: verified replay gives the largest gain (8.5–13x in PreAct; 3 min 18 s → 8.8 s in agent-device), while on real iPhones XCUITest settle waits alone can take 6–11 s per tap. |

## Who thinks, providers and search

| Note | Finding |
|---|---|
| [Every Claude of the account, and how much each is to think](2027-01-02-every-claude.md) (2027-01-02) | Claude Code names all models of the account with their levels of effort in 0.2 s without asking one; Sonnet, Opus, Haiku and Fable at low, medium and high all did 7 of 7 easy requests, first line after 1.0 to 1.6 s, so only hard requests would tell them apart. |
| [Web search with each provider's own key](2026-12-29-search-by-provider.md) (2026-12-29) | OpenRouter Exa ($0.007/call) and OpenAI ($0.010/call) support single-call search caps, while Gemini ($0.014/query after 5,000 free) and xAI ($0.005/call) lack reliable per-request caps and are left off. |
| [Other models on the simulated phone](2026-12-29-other-models.md) (2026-12-29) | Local Qwen 3.5 4B (abliterated Q4_K_M) passed only 1 of 32 real-life cases (0 of 8 short), paid bills and deleted appointments unasked, and exposed two simulated financial buttons that raised no consent card. |
| [OpenRouter routing and session affinity](2026-12-29-openrouter-routing.md) (2026-12-29) | Alternating 20-turn runs with `meta/muse-glimmer-1.5` showed `provider.sort = "latency"` plus `session_id` gave no gain (0.74 s vs 0.64 s median first word; 90 % vs 92 % cache hits), so the Mac sends neither. |
| [Who may think for the app on the phone](2026-12-28-who-thinks-on-the-phone.md) (2026-12-28) | Calling the Claude app via "Ask Claude" breaches Anthropic's consumer terms for automated apps (ruling out earlier Shortcut ideas); Max/Ultra/Team include $20–$200/month in API credits, and OpenRouter explicitly allows own-key mobile apps. |
| [Claude web search called directly over HTTP](2026-12-28-looks-up-directly.md) (2026-12-28) | Design for `Direct::look_up` using `web_search_20260318` ($10 per 1,000 searches, capped at one search per turn, ~$0.17 held up front on Sonnet 5.6); no real server called yet. |
| [Claude asked directly over HTTP](2026-12-28-claude-directly.md) (2026-12-28) | Design for `brain/direct.rs` on `anthropic` 0.5.0 with TRACE logging and redirects off, prompt caching on, and a per-request/per-day money purse in `purse.rs`; live caching and truncation remain untested. |
| [Would a decision model make Freefall faster?](2026-12-26-decisions.md) (2026-12-26) | Only 18 of 90 logged thoughts are simple enough for a decision model (at most 4 % total and 0 % median speedup); rephrased habits look up in 5.5 ms, and telling Claude not to think was reverted after hurting accuracy (43/48 → 35/48). |
| [Brain providers, decision models and permission modes](2026-12-25-providers.md) (2026-12-25) | Keeps the Claude plan via `claude -p` (0.69–0.8 s) as default, adds Claude API and Sign in with ChatGPT, and defines three permission modes; its "four gate holes" claim was noted as outdated in [What the skeptic found](2026-12-25-skeptic.md). |
| [On-device models and runtimes for iPhone 17 Pro](2026-12-24-on-device-models.md) (2026-12-24) | On A19 Pro GPU/ANE, 2B 4-bit models estimate ~1–3 s/step foreground (4–9 s CPU-only), apps get 3.4 GB RAM (6 GB with entitlement), GPU is blocked in background, and the best 2B GUI model scores 68 % AndroidWorld vs 98 % large. |
| [Free cloud LLM/VLM inference options](2026-12-24-free-cloud-inference.md) (2026-12-24) | No single free tier is both fast and high-volume: Groq dropped to 100 RPD/model (~0.5–1.5 s est.), Gemini Flash-Lite (~500 RPD) trains on unpaid content outside EEA/UK/CH, and local Mac Gemma 4 E2B runs ~1.7 s/step. |

## Safety, passwords, memory and long jobs

| Note | Finding |
|---|---|
| [What Safari says of the open site](2026-12-29-safari-address.md) (2026-12-29) | In an iOS 27.2 Turkish simulator, Safari exposes the host in the `Adres` field (`TabBarItemTitle`) with "güvenli değil" on HTTP, but hides the address while the keyboard is up until `Bitti` is pressed. |
| [What leaves the phone](2026-12-27-what-leaves-the-phone.md) (2026-12-27) | Source audit of every data path from phone to Mac and AI providers (including speculative partial speech before he finishes speaking), proposed Turkish consent wording, and missing `PrivacyInfo.xcprivacy` manifests. |
| [What the skeptic found](2026-12-25-skeptic.md) (2026-12-25) | Fact-checked 63 claims from the 2026-12-25 notes (47 held, 5 wrong, 11 unproven), showed `/clear` resets `claude -p` context in 0.39 s without a new process, and flagged that the phone's iOS 27.2 beta 4 expires on 2027-01-19. |
| [What the two code reviews found](2026-12-25-reviews.md) (2026-12-25) | Checked all 19 items from the first review and 9 from the second against code and tests (including 55 of 55 live consent cases); confirmed JPEG screenshots and `set_value` do not work on the phone. |
| [Logins and passwords without exposing secrets](2026-12-25-passwords.md) (2026-12-25) | Fixed Rust code can trigger iOS AutoFill with Face ID and Stolen Device Protection set to Always so no password reaches Claude, after masking generated passwords; its "no protection today" claim was soon fixed ([What the skeptic found](2026-12-25-skeptic.md)). |
| [What he told is found again in other words](2027-01-02-memory-by-meaning.md) (2027-01-02) | Search words that the keeper writes beside each fact find it for 35 to 37 of 40 requests in other words instead of 8; telling every fact with every request was used more, and put his home and his daughter's school into questions to the internet. |
| [Memory, habits and phone usage](2026-12-25-memory.md) (2026-12-25) | A small encrypted fact list written by Sonnet 5.6 after each talk scored 24/24 on extraction, lifted right first plans from 6/12 to 12/12, and prefix-searched 5,000 Turkish facts in 0.6 ms; `mobilenotifications` no longer reports foreground apps on iOS 26.1+. |
| [Long multi-app jobs and crash safety](2026-12-25-long-tasks.md) (2026-12-25) | Proposes 2–6-part job plans with an on-disk ledger synced before every irreversible press (models duplicate 56 % of in-flight writes); its claims on multi-app joints and needing new Claude processes were overturned in [What the skeptic found](2026-12-25-skeptic.md). |
| [The audit of 2026-12-25, point by point](2026-12-25-audit.md) (2026-12-25) | Checked a phone-less audit of commit `72b17a8`: confirmed simulator audio crashes without a sound device and missing-Claude exits after 0.02 s, and refuted two false Turkish/VoiceOver claims. |

## Voice, Turkish and English

| Note | Finding |
|---|---|
| [Turkish and English together: hearing, waking, speaking](2026-12-28-two-languages.md) (2026-12-28) | Apple's transcribers accept one language at a time (93–99 % word errors on the other language); Vocal Shortcuts learn by sound without a language setting, and Supertonic 3 carries both languages in ~145 MB but is archived. |
| [English words in Turkish sentences](2026-12-28-english-words.md) (2026-12-28) | On macOS 26.6.2, `contextualStrings` raised English tech words in Turkish from 30 to 39 of 140, while a custom language model with inflected pronunciations doubled it to 65 of 140 (8 MB) except "komite" → "commit'e" (4/8); iPhone file access is unverified. |
| [How people speak Turkish to a phone (Reflex corpus)](2026-12-27-reflex-corpus.md) (2026-12-27) | Built 765 dev and 278 held Turkish sentences plus three blind 180-sentence exams; lifted plain-order recall (23 → 46 of 74 on the second exam) at 0.21 ms median parse time on Linux with 0 wrong actions across all three blind exams. |
| [English across Freefall: inventory and design](2026-12-27-english-inventory.md) (2026-12-27) | Counted 507 Turkish-letter literals in shipping app targets and 908 in `mac/src` production code; separates owner speech language from iOS screen language and isolates consent words into their own PR and exam. |
| [Turkish voice synthesis on phone and Mac](2026-12-25-voice.md) (2026-12-25) | The bundled Rust Pocket TTS CPU engine meets the 150 ms goal on the phone (42–75 ms to first samples, 68 ms behind other apps); EMA Lightning leads small open models on Mac (35 MB, 25–57 ms), though its 49-vote arena lead was flagged provisional in [What the skeptic found](2026-12-25-skeptic.md). |

## Triggers, looks and the Dynamic Island

| Note | Finding |
|---|---|
| [Arriving and leaving](2026-12-30-places.md) (2026-12-30) | `CLMonitor` with "Always" is used for plans of a place; Apple names about 200 m and 20 s before a crossing is reported, 20 conditions per app, and an engineer about 30 s of runtime; not tried on a phone. |
| [Starting without opening the app, and an island that stays](2026-12-26-island.md) (2026-12-26) | Measured on the phone: ActivityKit's undeclared `automaticDismissOption = .never` kept the expanded island open for 17/17 s over Settings across 35 live updates; Double Click on Camera Control keeps a fallback while SpringBoard logs the first click. |
| [Hardware triggers: Camera Control, Action button and side button](2026-12-25-triggers.md) (2026-12-25) | Camera Control always opens the app in front and kills it after 10 s without a camera unless it steps aside; Action button starts `TalkControl` locked or behind apps (322–376 ms reported on iPhone 17 Pro); side button is Japan-only. |
| [Multiple looks, icons, fonts and Dynamic Island](2026-12-25-look.md) (2026-12-25) | Script-written `.icon` folders build with XcodeGen 2.46 (7.4 MB filtered for three icons) and 51 of 53 open font families cover Turkish (Orbitron and Fredoka miss `ğ ş İ`); its fixed-tint cure for Lock Screen cards was questioned in [What the skeptic found](2026-12-25-skeptic.md). |
| [Liquid Glass, light and Metal shaders](2026-12-25-glass-and-shaders.md) (2026-12-25) | Summarizes Apple's Liquid Glass rules (controls only, never content) and Metal shader behavior (premultiplied color arguments, 839 MB MetalToolchain); the island keeps plain shapes because widget shader support is unverified. |

## What iOS offers and tools

| Note | Finding |
|---|---|
| [What Siri can hand to Freefall](2026-12-30-siri.md) (2026-12-30) | An App Shortcut phrase takes no free `String`; Siri AI tool intents need iOS 27.3, are not in the EU on iPhone and would take the App Shortcuts from Siri; no public way runs another app's intent. |
| [Agent skills and little-known iPhone features](2026-12-28-little-known.md) (2026-12-28) | Checked six directions against sources: stale iOS 27.3 pairings that fail only at the listener, Power Profiler for per-extension battery traces, Apple CDN associated-domain links, and Xcode 27.3's built-in Apple agent skills. |
| [A lighter iOS simulator](2026-12-27-simulator.md) (2026-12-27) | Switching off 173 simulator services with SimSlim on an M4 16 GB Mac cut resting memory from 2.79 GB to 0.67 GB (277 → 86 processes) and app test time from 39 s to 27 s (30/30 passing), letting four simulators run at once. |
| [Unused iOS capabilities](2026-12-26-apple.md) (2026-12-26) | `WeatherKit` needs both Capabilities and App Services ticked, `MKLocalSearch` finds nearby places in 0.25–0.4 s vs 8–10 s, AX attributes 8 and 9 duplicate children, and phone logs confirmed Vocal Shortcuts pause on a dark screen off-charger. |
| [Shortcuts as hands without a screen](2026-12-25-shortcuts.md) (2026-12-25) | Read 402 Shortcuts actions in iOS 27.2 binaries, including `WFNotificationTrigger` (silent background launch), system toggles, `getonscreencontent`, and `askllm` (Apple/PCC model without an entitlement); none tried on the phone. |
| [Apple public frameworks path at zero cost](2026-12-24-apple-public-path.md) (2026-12-24) | A free Personal Team expires every 7 days and cannot sign Network Extensions, PCC, or background GPU/ANE inference (ANE restricted in background since iOS 27); on-device AFM 3 runs 3B/20B sparse with 4–8K context and supports Turkish. |

## Other agents

| Note | Finding |
|---|---|
| [Other phone agents beside Freefall](2026-12-29-others-and-us.md) (2026-12-29) | No shipping assistant operates arbitrary iPhone screens, Gemini's Android beta has no Turkish, Doubao shut down after 175 apps opted out, and Freefall's main gaps are map-checked multi-step plans and strict schemas for non-Claude providers. |
| [Mobile Dive compared with Freefall](2026-12-27-mobile-dive.md) (2026-12-27) | Source comparison with `PallavAg/mobile-dive` caught Freefall's missing stop-during-judge check (fixed the same day), unauthenticated lock-screen consent, fixed port 49152 and flicking scrolls, while Freefall leads on name-based taps (0.28 s vs 1.3–1.8 s/step). |
| [OpenAI Skydive and real-time computer-use agents](2026-12-24-skydive-teardown.md) (2026-12-24) | Teardown of Skydive (GPT-6.1 Terra over WebRTC H.264/Opus, 17x–26x faster reaction and 2 min vs 11 min on OSWorld 2.1, $100+/mo, Mac/Windows only) and early clones including Mobile Dive (23 ms taps on iPhone 18 Pro) and Opensky (0.91–1.58 s on Gemini Live). |
