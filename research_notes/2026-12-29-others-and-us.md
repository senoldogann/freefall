# Others and us: phone agents as of 2026-12-29

Web research only. Nothing was installed, run, paid for or tried on a phone.

**Labels:**
- **[M]**: measured and published by the authors (paper, repository).
- **[V]**: vendor claim or announcement.
- **[P]**: press or secondary report.
- **[G]**: my own guess or estimate.

**Not repeated here.** Our notes already cover these. Of the 2026-12-24 notes in `iPhone otonom ajan mimarisi/`:
- `agent_speed_techniques.md` covers PreAct, ExecDroid, DeltaReplay, ScopeAct, Minitap, iOSWorld, looktap, BlinkAgent, PastForward, MobileExplorer, Eidolon, HybridSpec and the AndroidWorld leaderboard.
- `skydive_teardown.md` covers Skydive, Mobile Dive, Opensky and FlashCUA.

The 2026-12-25 to 2026-12-29 notes named in the task are not repeated either.

**How Freefall's status was judged.** Where Freefall "has" something, the file is named. That comes from a skim of `origin/main`; no code was run. "Unclear" means I did not see it, not that it is absent.

## Short answer

- **No shipping assistant operates the screens of any app on an iPhone.** None was found. What exists on iPhones:
  - Siri AI acts through App Intents.
  - ChatGPT and Grok reach a handful of Apple apps.
  - Skydive reaches an iPhone only through iPhone Mirroring on a Mac.
- **The one product that operates other apps' screens is Gemini's screen automation on Android.** It is a beta, limited to a list of apps, and runs in an on-device virtual phone. It works in English, Japanese, Korean and Spanish. **No Turkish.**
- **Its Chinese counterpart was switched off.** ByteDance's Doubao phone agent went off on 2026-12-14, after 155–175 apps refused to be operated and a regulator required that apps declare consent first.
- **The closest open-source projects are iPhone apps of the same shape.** Mobile Dive, Poki and iCTRL publish speeds of the hands, but no task success on real use.
  - iCTRL's taps take about 0.28 s in the median, 0.42 s at p50 across 8 apps. Freefall's take 0.27–0.46 s, so the hands are on par [G].
  - The model is still the lever.
- **AndroidWorld is solved.** Its leaderboard was archived in November 2026 with several 100 % entries. The hard benchmarks score far lower: MobileWorld 51.7 %, iOSWorld 52 %.
- **What still cuts model calls in 2025–2026 papers:**
  - App knowledge used to plan several steps at once, checked against the app's known transitions: GraphPilot uses 1.03 instead of 4.54 calls per task.
  - Verified reuse of routes: MATE goes from 14.2 to 6.8 calls per task.
  - Several actions per call, each checked against the live UI: UFO2 needs 11–51.5 % fewer steps.
- **Freefall already has most of the published techniques.** The gaps are in section 3.

## 1a. Open source, closest first

| System | What it is | Thinks where, with what | Published numbers | Close to us because |
|---|---|---|---|---|
| [Mobile Dive](https://github.com/PallavAg/mobile-dive) (Apache-2.0, public since 2026-12-18) | iPhone app, iOS 27+. Pairs with its own phone, streams the screen as video, taps through developer services, voice. | Skydive through a ChatGPT sign-in, or its own model through OpenRouter. | [M] 1.3–1.8 s per step. Own-model test, 7 tasks × 2 ([Checks](https://github.com/PallavAg/mobile-dive/blob/main/Docs/Checks.md)): Sonnet 5.6 low 14/14 at 1.3 s/step; DeepSeek V4.1 Flash 10/14 at 0.5 s/step. Faster models took more steps, so total time was about the same. | No Mac, voice. But it works from pictures, in English (see `2026-12-27-mobile-dive.md`). |
| [Poki](https://github.com/JosssphZhou/poki) (AGPL-3.0, app 0.5.7) | iPhone app. Developer Mode and a local VPN route to 10.7.0.1. "Reads the screen", taps, types, scrolls. | ChatGPT sign-in, or keys for Anthropic, OpenAI, Gemini, DeepSeek, OpenRouter or any OpenAI-compatible server. | None in the README. | The same product shape: voice and the Action button, Dynamic Island progress, saved skills. Payments, deletions and Wallet "always stop for your confirmation". |
| [iCTRL](https://github.com/OpenMinis/iCTRL) (Apache-2.0 since 1.32.0) | XCUITest runner on the phone, JSON-RPC for outside agents. Tree with `visible_only`/`max_children`; OCR when the tree is thin. Fork with a voice agent: [CHU1PC/iphone-use](https://github.com/CHU1PC/iphone-use). | Any external agent. | [M] Taps about 280 ms median; p50 416 / p90 593 ms across 8 apps; element lookup 0.3–1 s; OCR about 0.5 s. | Hands like ours. A `ref` is resolved again at tap time; a circuit breaker stops queued calls. |
| [iphone-control](https://github.com/NonBytes/iphone-control), [iphone-cli](https://github.com/HyunSeob/iphone-cli) | Drivers that run on a computer: MCP, accessibility tree, no Xcode or WDA. | Claude Code, Codex. | None. | Same developer-service route, but always tied to a computer. |
| [Mobilerun](https://github.com/droidrun/mobilerun) (MIT) | Android; iOS through closed `mobilerun-ios` binaries. | Any provider. | [M, self-submitted] 100 % pass@1 on AndroidWorld with GPT-6 Astra (`agent_speed_techniques.md` §6). | A framework, not a phone app. |
| [mobile-use](https://github.com/minitap-ai/mobile-use) (Minitap, Apache-2.0) | Android. iOS only in simulators: "Physical iOS devices are not yet supported" (README, read 2026-12-29). | OpenAI, Google, xAI, OpenRouter, Anthropic, any OpenAI-compatible. | [M] 100 % on AndroidWorld; pass^3 94.0 %; median 281 s per task against 137 s for a single agent ([paper](https://arxiv.org/abs/2602.07787)). | Role split and checks. Many calls per task. |
| [Google ARTEMIS](https://github.com/google/artemis) (Apache-2.0) | Android only, iOS "on the roadmap". Element indices first, pixels as fallback. | Gemini, Claude, GPT-4o, Qwen-VL; local models through an OpenAI-compatible endpoint. | [V] "Flash" profile 3–5 s per step; "Pro" (planner, operator, checker) 15–40 s per step; "99%+" on AndroidWorld, method not given. | Checks each action against the live tree before it runs ("XML-first, pixel fallback"), action bursts, compressed history. |
| [Open-AutoGLM](https://github.com/zai-org/Open-AutoGLM) | Android over ADB. AutoGLM-Phone-9B for Chinese apps, plus a multilingual variant. | Self-hosted with vLLM or SGLang. | [P] 36.2 % on AndroidLab ([third-party blog](https://codersera.com/blog/run-autoglm-phone-9b-android-automation-guide/amp/), not checked). | An open 9B phone model. |
| Screenshot model families | [UI-TARS-2](https://arxiv.org/abs/2509.02544) (2025-09). [MAI-UI](https://arxiv.org/abs/2512.22047) (2025-12; 2B to 235B-A22B). [Ferret-UI Lite](https://arxiv.org/abs/2509.26539) (Apple, 3B, on the device). | Cloud or on the device. | [M] UI-TARS-2: AndroidWorld 73.3. MAI-UI: AndroidWorld 76.7 %, MobileWorld 41.7 %; its device–cloud router uses ">40 %" fewer cloud calls. Ferret-UI Lite: AndroidWorld 28.0 %, OSWorld 19.8 %. | Pictures, not text. No Turkish results found for any of them. |

## 1b. Commercial assistants that act in apps

| Product | Since | How it acts | Languages, places | Numbers | Source |
|---|---|---|---|---|---|
| Gemini screen automation (Gemini app, Android) | Beta since 2026-02-25 | Operates selected apps in "an on-device virtual phone environment"; the user keeps his phone. Permission per app (always / ask / never). Hands over sign-in and payment. The final step is confirmed in the chat. Daily limits. | English, Japanese, Korean, Spanish. India, Japan, Korea, UK, US. Pixel 10/11, Galaxy S26, Z Flip/Fold 8, Motorola Signature 27. | None published. [P] "still limited". | [Google help](https://support.google.com/gemini/answer/16940971) (read 2026-12-29); [TechCrunch](https://techcrunch.com/2026/02/25/gemini-can-now-automate-some-multi-step-tasks-on-android) |
| Gemini Intelligence and AppFunctions | 2026-05-12 | Task automation "without requiring code" from apps. Apps may also offer tools through AppFunctions ("MCP-like"), in private preview, e.g. KakaoTalk. | Rolled out in waves from summer 2026. | [V] "local execution of 25 apps' use cases". | [Android Developers blog](https://developer.android.com/blog/posts/building-for-the-intelligence-system-on-android) |
| Gemini Computer Use, for developers | 2025-10 (2.5); built into Gemini 3.x | Screenshot in, function calls out: `open_app`, `click`, `type`, `go_back`, … | — | [V] AndroidWorld 69.7 % against Claude Sonnet 4's 62.1 %, run by Google. Median about 225 s on Online-Mind2Web (web). | [Google](https://blog.google/technology/google-deepmind/gemini-computer-use-model/); [Schmid 2026-06-25](https://www.philschmid.de/gemini-android-use) |
| Siri AI (Apple) | iOS 27 beta; 27.3 on 2026-12-15 | Acts through the App Intents that apps declare (App Schemas). 27.3 adds 30+ actions in Apple's apps: move meetings, act on many mails at once, schedule messages, organize files and photos. No sign of operating arbitrary screens. | Turkish since 27.3; not on iPhones in the EU (Apple pages cited in `2026-12-29-what-else.md`). | None. | [9to5Mac](https://9to5mac.com/2026/12/15/ios-27-3-gives-siri-ai-these-30-new-app-actions-as-revealed-by-apple/); [WWDC26 240](https://developer.apple.com/wwdc26/240) |
| OpenAI | Skydive 2026-12-14 (desktop only: Mac, then Windows) | iPhone apps only through iPhone Mirroring on a Mac (press test 2026-12-15/16). ChatGPT and Dots act in Reminders, Home, Contacts and Alarms (2026-12-17/18). Plus and Pro only, per secondary reports. Android 1.2026.328 holds unreleased prompts for calls, SMS and reading the screen. | — | None. | [unwire.hk](https://unwire.hk/2026/12/16/chatgpt-skydive-mac-iphone-mirroring-app-control/ai/); [9to5Mac](https://9to5mac.com/2026/12/17/chatgpt-apple-watch-dots-mac-menu-bar/); [Android Authority](https://androidauthority.com/chatgpt-android-call-text-view-screen-3740765) |
| Anthropic | 2026-03-23 | Computer use on macOS (research preview). The phone only directs and watches (Dispatch; Cowork on iPhone since 2026-07-07). Engadget notes that the phone's own tasks are not automated. | — | None. | [SiliconANGLE](https://siliconangle.com/2026/03/23/anthropics-claude-gets-computer-use-capabilities/); [Engadget](https://engadget.com/2209495/now-you-can-direct-anthropic-claude-cowork-ai-from-your-phone); [MacRumors](https://macrumors.com/2026/07/07/claude-cowork-mobile-web) |
| xAI Grok Bot | 2026-10-22 | Calendar, Reminders, Contacts "and more" on iOS and Android, with an Allow for each app. No iMessage. | — | [P] One tester found it "flaky". | [iPhone in Canada](https://www.iphoneincanada.ca/2026/10/23/grok-bot-phone-apps-ios-android/) |
| Meta Muse | 2026-09-08 | Connected apps with access he chooses (mail read only or read and send). Payments through Stripe Link. Asks before sending or buying. | US | None. | [Meta](https://about.fb.com/news/2026/09/introducing-muse-personal-ai-agent/) |
| Alibaba Qwen app | 2026-01-15; all of Taobao in May | Its own ecosystem's interfaces, not screens: orders, real phone calls ("Task Assistant", beta). | China | None. | [Alibaba](https://www.alibabagroup.com/document-1948497434959151104); [TNW](https://thenextweb.com/news/alibaba-integrates-qwen-ai-with-taobao) |
| ByteDance Doubao phone (ZTE nubia) | 2025-12-01; off 2026-12-14 22:00 | A GUI agent that tapped through other apps. See the timeline below. | China | None. | [x-cmd blog citing Chinese outlets, 2026-12-15](https://www.x-cmd.com/es/blog/261215-doubao-phone-agent-shutdown/) [P] |
| Honor YOYO, Perplexity Assistant, Rabbit | 2025–2026 | Agents for selected apps (YOYO); system-level on Galaxy S26 (Perplexity); an Android agent and OS3 (Rabbit). | — | None. | [Huawei Central](https://www.huaweicentral.com/yoyo-is-first-android-ai-agent-to-integrate-deepseek-v4-honor/amp/); [TechCrunch](https://techcrunch.com/2025/01/23/perplexity-launches-an-assistant-for-android); [Rabbit](https://www.rabbit.tech/updates) |

**How the Doubao phone was shut down** [P]:
- 2025-12-03: WeChat banned simulated key presses and automation scripts.
- 2026-09-14: Doubao introduced a protocol for apps to declare whether they accept being operated.
- From 2026-10-14: 155 apps, later 175, opted out.
- 2026-11-06: a notice of the ministry (MIIT): "without declared consent, an agent may not forcibly invoke or access an app".
- 2026-12-14 22:00: the system-level agent went off.

What this means for us:
- No vendor publishes success rates or time per task for real phones.
- Nobody offers a Turkish phone agent.
- A third-party app on iOS cannot run a second, invisible copy of the phone the way Gemini does. That is a guess: nothing like it was found in Apple's documentation.
- The Doubao story is a risk that app makers may block screen agents.

## 1c. Academic work and benchmarks, 2025–2026

| Work | Date | What | Numbers |
|---|---|---|---|
| [MobileWorld](https://arxiv.org/abs/2512.19432) | ACL 2026 | 201 tasks; 27.8 steps on average, against 14.3 in AndroidWorld | [M] Best framework 51.7 %, best end-to-end model 20.9 % at release; MAI-UI later 41.7 % |
| [iOSWorld](https://arxiv.org/abs/2606.09764) | 2026-06-08 | 133 tasks in 26 SwiftUI apps, simulator | [M] Best 52 % (Opus 4.6, picture plus XML); XML costs about 3,100 tokens a step and hurts small models (`agent_speed_techniques.md` §2) |
| [UINav, online RL on live iOS apps](https://arxiv.org/abs/2610.39264) | 2026-10-29 | 8B agents trained with online RL (a planner plus a grounding model) | [M] "outperform Gemini-3.5-Flash and tying with Gemini-3.1-Pro on real iOS applications". No rates in the abstract. |
| [MPR-GUI-Bench](https://arxiv.org/abs/2512.00756) | v2 2026-04-28, ACL 2026 | Perception and reasoning in English, Chinese, French, Russian, Japanese and Thai. **No Turkish.** | [M] English is ahead of every model's non-English average in its Table 2; for Gemini-2.5-Pro about 10 points (computed from the table by the reader, not checked). Widest gaps in locating elements (82.0 English against 38.3 Thai for Intern2.5VL-8B). The fix, GUI-XLI, needs the model's hidden states, so it cannot be used with API models. |
| [AndroidFlux](https://arxiv.org/abs/2610.34384) | 2026-10-25 | Recovery, measured from checkpoints before, at and after the first error | [M] Recovery "only partially correlates" with clean-start success; explicit reasoning helps only models trained with RL on GUIs |
| [VeriGUI, "Don't Act Blindly"](https://arxiv.org/abs/2604.05477) | 2026-04-07, ACL 2026 | The model writes what it expects, then checks the effect of its action; trained model | [M] "significantly reduces failure loops". No numbers in the abstract. |
| [Tool-mediated GUI failures](https://arxiv.org/abs/2610.31698) | 2026-10-21 | 335 real failures in 40 open-source agent tools | [M] 11 patterns; 119 failures silent (no fail-stop); something incorrect in 86.6 % |
| [The Constraint Tax](https://arxiv.org/abs/2605.26128) | 2026-05-20 | Strict output formats on models under 3B | [M] With a strict tool-call schema, 100 % valid but executable accuracy 91.5 % → 48.0 % (Qwen2.5-1.5B). Advice: "reason free, constrain late". |
| [GraphPilot](https://arxiv.org/abs/2601.17418) | 2026-01-24 | Knowledge graph of an app → whole plan in one call; a validator checks it against known transitions | [M] 1.03 instead of 4.54 LLM calls per task; 74.1 % done against 65.2 % (Mind2Web) and 62.0 % (AutoDroid); latency −70.4 % and −66.7 %; the validator adds 1.3 points. GPT-4o, DroidTask. |
| [MATE](https://arxiv.org/abs/2611.25526) | 2026-11-19 | Execution layer: a gate before each action and verified reuse of routes ("PTR") | [M] High-risk blocking 29.7 % → 97.0 % (GPT-4o, MobileSafetyBench), costing 7 extra calls (4.2 %) and 13 s (3.7 %). Calls per task 14.2 → 6.8 and success 41.4 % → 67.2 % (setting D=6). After five passes of recurring tasks: 95.7 %, total calls 1,711 → 280. |
| [UFO2](https://arxiv.org/abs/2504.14603) | 2025-04 | Several predicted actions per call, each checked (`is_enabled`, `is_visible`) right before it runs; stops at the first change | [M] Steps −11 % (WAA) to −51.5 % (OSWorld-W, o1). Success unchanged or +2 points. |
| [Mobile-Agent-E](https://arxiv.org/abs/2501.11733) | 2025-01 | After each task, reflectors write "Tips" (lessons) and "Shortcuts" | [M] GPT-4o satisfaction 75.1 → 86.9, termination errors 32.0 → 12.0. Claude-3.5 75.5 → 83.0. Gemini-1.5 about unchanged. Seconds per operation slightly lower. |
| [Efficient GUI Agents survey](https://arxiv.org/abs/2609.02309) | 2026-09-02 | Taxonomy: observation, memory, action, runtime | Names "honest accounting of verifier cost" as an open problem. No ranking by numbers. |

## 2. Techniques, who uses them, and Freefall today

| Technique | Who, and the published effect | Freefall today |
|---|---|---|
| **The API enforces the action format** (tool calls, strict JSON schema) | Gemini Computer Use returns function calls ([Schmid](https://www.philschmid.de/gemini-android-use)). [V] OpenAI's strict schemas follow complex schemas 100 % of the time, against under 40 % for gpt-4-0613; the first call with a new schema is slower, up to a minute for complex ones ([OpenAI 2024-08-06](https://openai.com/index/introducing-structured-outputs-in-the-api/)). OpenRouter decides support per endpoint; `require_parameters: true` routes only to endpoints that support it, and some endpoints treat the schema only as a "hint" ([docs](https://openrouter.ai/docs/guides/features/structured-outputs)). [M] A format forced from the first token costs small models correctness (Constraint Tax). Agent-S parses an action as code and asks again when it is malformed ([PR 377](https://github.com/simular-ai/Agent-S/pull/377)). | **Partly.** A strict schema exists for some forms (`mac/src/brain/chat.rs`). Action lines are text; a line that is not an action is sent back with a request to write the step alone on its line (`mac/src/agent.rs`). Since #260 a step glued right behind a sentence is taken: 97 of 105 lines that meta/muse-glimmer-1.5 wrote beside its steps were such. |
| **Several actions per call, each checked against the live screen just before it runs** | UFO2 (above); ARTEMIS "action bursts"; Mobile Dive batches | **Has.** Several lines per thought, each name found on the current page. Asking for more lines was measured and dropped: refused lines doubled (`2026-12-29-what-else.md`). |
| **A gate before each action** | MATE (above); ARTEMIS Safety Net; Gemini, Poki and Muse confirm payments | **Has.** Consent cards, the second model as judge, B0. |
| **"Did it work?": the effect of each step** | VeriGUI states the expected effect; Minitap reads typed text back (`agent_speed_techniques.md` §7); iCTRL finds the element again at tap time; Mobile Dive refuses a tap where the screen changed; Skydive stamps each command with its frame. [M] 119 of 335 tool failures were silent. | **Partly.** After a tap: "nothing changed on the screen; tap it once more only if you are sure", and nothing is pressed twice by itself (`mac/src/agent/press.rs`). For typing, switches and fields: unclear. |
| **Stopping loops, a budget** | VLAA-GUI's loop breaker roughly halves wasted steps for loop-prone models ([paper](https://arxiv.org/abs/2604.21375)); Minitap watches for repeated screens | **Has.** 12 looks without a new page end the task; at most 80 looks, the last with an honest summary; two denied consents end it (`mac/src/agent.rs`). |
| **Verified reuse of learned routes** | MATE PTR, PreAct, ExecDroid, DeltaReplay | **Has.** Ways (S6), the same requests in other words (S22). |
| **App knowledge before the thought; whole plans checked against known transitions** | GraphPilot (above); ActionEngine, 3.2x lower latency on the web (`agent_speed_techniques.md` §3) | **Partly.** Maps reach the model as `<map>` (`mac/src/core/prompt.rs`). A check of written lines against recorded transitions: not seen. |
| **Lessons written after a task** | Mobile-Agent-E Tips (above) | **Unclear.** Ways and maps are learned by code from what worked; the memory keeps his facts. |
| **Interfaces instead of screens** | Siri AI and App Intents; Android AppFunctions; Qwen, ChatGPT and Grok on iPhone apps. [M] Mixing GUI with shortcuts: up to 68.3 % success and 39 % more efficient ([MAS-Bench](https://arxiv.org/abs/2509.06477)). [M] Tools per app lifted Qwen3.5 from 12.8 % to 24.8 % on iOSWorld. | **Partly.** Links into apps and Settings, the hands (EventKit, AlarmKit), abilities. Third-party App Intents through shortcuts are planned (N3). |
| **A small or fast model for steps or side judgments** | [V] MAI-UI's device–cloud router: ">40 %" fewer cloud calls. Minitap: the deciding role must stay frontier, 78.9 % → 10.0 % otherwise. [M] Mobile Dive: faster models took more steps, total time about the same. | **Tried.** A smaller Claude took 0.59 instead of 0.69 s and failed 1 of 10 (`2026-12-25-10x-hunt.md`). A local 4B model got 1 of 32 right (`2026-12-29-other-models.md`). |
| **Reading or deciding ahead** | MobileExplorer, PastForward, Eidolon (`agent_speed_techniques.md`) | **Has.** The page is read while he speaks (#49); the search runs beside the thought. At most 5 % is left (`2026-12-29-what-else.md`). |
| **Prompt caching, one provider kept** | "Don't Break the Cache" (`agent_speed_techniques.md` §5) | **Has.** `cache_control` for Claude (`mac/src/brain/direct.rs`). OpenRouter keeps a talk on one server by itself; sorting by latency brought nothing (`2026-12-29-openrouter-routing.md`). |
| **Working where the owner does not see it** | Gemini's virtual phone; MATE's small overlay | **Not possible on iOS** for third-party apps (guess: not found in Apple's documentation). |
| **Recovery measured separately** | AndroidFlux | **Unclear.** `mac/tests/jobs.rs` breaks the connection and the services, not the model's own wrong turns. |

## 3. What Freefall lacks, ranked by expected effect on his waiting and on right results

### 1. Lines for pages the map already knows, checked before they run

**Evidence.**
- GraphPilot: 1.03 instead of 4.54 calls per task, latency −67 to −70 %, success higher, and its validator adds 1.3 points.
- UFO2: 11 to 51.5 % fewer steps at equal success.
- MATE: calls per task 14.2 → 6.8.

**Freefall today.**
- Maps reach the model.
- Several lines per thought work.
- More lines doubled the refused ones, because they named things that were not yet on the screen.

**What is missing.**
- Check the written lines against the map's recorded transitions (page, press, next page) before anything runs.
- Send back only the line that does not fit.
- Run the rest, and stop at the first page that differs.
- Risky steps keep a thought of their own.

**Effect** [G]: only long new requests in apps that are mapped. A thought saved is about 1.4 s in the median (`2026-12-29-what-else.md`).

**Cost.** Medium to high. **Risk.** Maps go stale after an app update.

**First test.** In the long requests of his log, count the lines whose next page is already in the map. Below a third, drop the idea (my threshold).

### 2. A strict action format for providers other than Claude

**Evidence.**
- OpenAI's strict schemas: 100 % against under 40 % [V].
- The Constraint Tax: a format forced from the first token halves correctness in small models. So the reasoning field comes first and the actions after it.

**Freefall today.** Action lines are text, with a re-ask. Lines glued to a sentence are taken since #260.

**What is missing.** For OpenAI-compatible endpoints: a schema with `reason` first and then `actions`, and `require_parameters: true` on OpenRouter. Claude keeps the text lines.

**Effect.** No refused or glued lines on endpoints that enforce the schema. This is the "any provider" order, line 6 of the plan. Wrong choices stay wrong.

**Cost.** Small to medium.

**Risk.**
- A new schema delays the first answer, up to a minute with OpenAI.
- Some endpoints only take it as a hint.
- Answers get longer.

**Test.** The hard exam for each provider: refused lines, thoughts, right answers.

### 3. Lessons per app from requests that failed or went the long way

**Evidence.** Mobile-Agent-E with GPT-4o: 75.1 → 86.9, termination errors 32 → 12. Gains are larger with stronger models.

**What is missing.** After a failure or a detour, the model writes one short note per app, in its own words only, never text copied from the page (because of injection). It is shown beside the map and removed as soon as a later run contradicts it.

**Cost.** Medium. **Risk.** A wrong lesson can stick.

**Test.** Run the exam twice in a row; compare thoughts and right answers on the second pass.

### 4. Other apps' App Intents through his shortcuts (N3, waiting for his word)

**Evidence.**
- Apple and Google both build agents on declared app actions: Siri AI's App Intents, Android's AppFunctions.
- MAS-Bench: up to 68.3 % success, 39 % more efficient.
- iOSWorld tools: 12.8 → 24.8 % for Qwen3.5.

**Effect** [G]: one line instead of 5–15 steps, for actions that exist (send, add, move).

**Cost.** Medium; it needs his shortcuts.

**Risk.**
- Siri AI is not available on iPhones in the EU.
- Whether a shortcut runs without opening Shortcuts on the screen is unclear.

### 5. Evidence before "done" with providers that have not passed the exam

**Evidence.**
- Minitap checks the goal on device evidence. Together with its other checks it adds 11.7 points.
- ARTEMIS has a checker for the final result.
- Our 4B exam: 30 of 31 wrong cases ended with "Done".

**Freefall today.** Code proves writes and deletes (`mac/src/agent/proof.rs`). For answers and other kinds of request: unclear.

**Cost.** One more thought, about 1.4 s, only with untested providers [G].

### 6. Effect feedback for typing, switches and fields, not only taps

**Evidence.**
- 119 of 335 tool failures were silent.
- Minitap reads typed text back.

**Cost.** Small: one look, about 0.06 s (`2026-12-29-faster-hands.md`).

**Test.** Count in the log how often a text is typed again and how often a switch step is repeated.

### 7. Recovery cases in the exam

**Evidence.** AndroidFlux: a model that does well from a clean start does not necessarily recover well.

**What is missing.** Start cases right after a typical wrong step: wrong chat, wrong tab, keyboard still open. The fixtures in `mac/tests/life` can be reused.

**Cost.** Small.

**Effect.** Indirect: it shows whether a prompt change makes recovery worse.

## Gaps

- No vendor publishes success or time per task on real phones. Gemini's beta and Siri AI's actions come with examples only.
- No benchmark or paper on Turkish GUI agents was found. MPR-GUI covers six other languages.
- Read only as abstracts, appendices or READMEs:
  - VeriGUI, AndroidFlux and UINav: no rates were seen.
  - Poki's Verification document.
  - The Chinese originals behind the Doubao story.
  - OpenAI's own release notes for the iPhone connections.
- Freefall's status comes from the task description and a skim of `origin/main`. The ranking of section 3 is my judgement from the published effects, not a measurement.
