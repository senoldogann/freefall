# Techniques that make a phone GUI agent fast and reliable (as of 2026-12-24)

## Evidence table and recommended picks

### Takeaway
The largest measured wins come from not calling the model at all (verified replay, 2.4x to 13x, or about 22x on one 9-action flow) and from calling it less and feeding it less. On a real iPhone, the post-action "settle" wait and the XCTest layer can cost as much as or more than model time, so the device driver is a first-class speed item.

### Cited Findings

| # | Technique | Measured speed effect | Effect on success | Setup | Source |
|---|---|---|---|---|---|
| 1 | Compiled replay with per-step screen checks, store only if verified | 8.5-13x faster, no per-step LLM calls | Store gate worth +1.75 to 2.6 tasks per benchmark | PreAct; AndroidWorld, OSWorld, WebArena | [PreAct](https://arxiv.org/abs/2606.17929) |
| 2 | Recorded script replay (no model) | 3 min 18 s to 8.8 s (9 actions) | 19/20 clean replays | agent-device, Android emulator | [Callstack blog](https://www.callstack.com/blog/3-minutes-with-an-agent-9-seconds-on-replay) |
| 3 | State-aware compiled programs | Latency -83% vs DroidRun | 88.8% vs 91.4%; open-loop replay only 14.7% | ExecDroid; AndroidWorld, Qwen3.6-Plus | [ExecDroid](https://arxiv.org/abs/2612.36465) |
| 4 | Selective trace reuse | 1.2-1.9x (AndroidWorld), 1.9-3.6x (real-device rows read); tokens about -80% | About 1-4 points lower success in the rows read | 7-9B models | [Reuse, Rewrite, or Reject](https://arxiv.org/abs/2610.31712) |
| 5 | Subgoal delegation to a cheap action selector | 98 s/task vs 175-464 s (1.8-4.8x); 5.3 VLM calls/task vs 18.7-85 | 96.3% vs 92.8% best baseline (extended budget); 81.0% official budget | ScopeAct; AndroidWorld emulator; paid APIs | [ScopeAct](https://arxiv.org/abs/2609.30186) |
| 6 | One-plan program over app state-machine memory | 3.2x lower latency, 8x lower cost | 91.2%, +8.5 pts | ActionEngine; web (WebArena), not mobile | [ActionEngine](https://arxiv.org/abs/2602.20502) |
| 7 | Deep links / APIs / scripts next to GUI actions | Up to 39% higher execution efficiency | Up to 68.3% success | MAS-Bench, Android | [MAS-Bench](https://arxiv.org/abs/2509.06477) |
| 8 | Action returns settled UI in the same call | Turns 36 to 18, tokens -63%, time 230 to 141 s (mid model); small model: time only -4% | Not measured; cost variance fell | 1 task, 3 runs, Android emulator | [Callstack blog](https://www.callstack.com/blog/3-minutes-with-an-agent-9-seconds-on-replay) |
| 9 | Compact text screen + act-by-label | About 1 KB/screen vs 14-191 KB per scenario for others; 12-13 calls vs up to 30 | 120/120 steps (tool test, not agent) | looktap; iOS/Android sim and real phones | [looktap](https://arxiv.org/abs/2612.31436) |
| 10 | Accessibility-tree compression | Tokens cut to 22% | +5.1 pts | OSWorld desktop | [A11y-Compressor](https://arxiv.org/abs/2605.00551) |
| 11 | Add accessibility XML to screenshot (iOS) | +about 3,100 tokens/step | Frontier: +18 to +26 pts; small models: -10 and -2 pts | iOSWorld, iOS simulator | [iOSWorld](https://arxiv.org/abs/2606.09764) |
| 12 | Faster XCTest runner instead of WDA | Tree read 0.08-0.135 s vs about 0.7 s (agent-device); tap+settle 1.0 s vs 2.8-3.3 s | Not measured | iPhone 13, USB; one pull request | [iphone-use PR 142](https://github.com/leeguooooo/iphone-use/pull/142) |
| 13 | Token pruning + predict action from prefill (on device) | 2.05 s/step, 2.2x faster than fastest baseline | +10.7 pts | BlinkAgent, Galaxy S26 Ultra | [BlinkAgent](https://arxiv.org/abs/2612.26032) |
| 14 | Reuse of decode output + early next-step inference | 1.63-2.36x per step on device | Maintained | PastForward, AndroidWorld | [PastForward](https://arxiv.org/abs/2609.32166) |
| 15 | Probe the UI while the model thinks | Steps and end-to-end latency -23% | Same or up to +5% | 2B on-device VLM, AndroidWorld | [MobileExplorer](https://arxiv.org/abs/2605.26546) |
| 16 | Speculative action drafted before thinking ends | Up to 1.44x per step | Not compromised | Eidolon, OSWorld desktop | [Eidolon](https://arxiv.org/abs/2612.21689) |
| 17 | Weak model acts, strong model reviews | 1.27x; strong-model tokens -87.8% | -2.24 score points | HybridSpec-CUA, OSWorld 2.0 | [HybridSpec](https://arxiv.org/abs/2612.00870) |
| 18 | Prompt caching with stable prefix | TTFT -13 to -31%; cost -41 to -80% | n/a | Web-research agent, not GUI | [Don't Break the Cache](https://arxiv.org/abs/2601.06007) |

### Inferences
Five techniques to pick for a free, fully autonomous iPhone agent, in priority order:
1. **Verified replay / compiled skills.** Record successful runs as programs with a screen predicate before each step, store them only after an independent re-run passes, and return to the model on any mismatch (rows 1-4). This is the only technique with order-of-magnitude gains, and it is free to run.
2. **Compact accessibility text with numbered refs, pruned to visible/interactive elements, with diffs; screenshot only on demand** (rows 9-11). Essential if the model is small or free-tier.
3. **A fast iOS device layer: fused act-settle-observe, adaptive settle, own XCTest runner** (rows 8, 9, 12). On a real iPhone this is likely the biggest non-model cost.
4. **Fewer model calls: subgoals with explicit completion criteria, batched actions, deep links/Shortcuts** (rows 5-7). Replay covers repeated tasks; this covers new ones.
5. **Deterministic action gate + read-back verification** (section on safety). It is required for full autonomy and adds little latency because it needs no model call for most steps.

Second-tier: weak-acts/strong-reviews routing and prompt caching.

### Gaps
- No row was measured end to end on a physical iPhone with an LLM agent. looktap and iphone-use measure the tool layer only.
- Speedups use different baselines and cannot be multiplied together.
- Nearly all sources are arXiv preprints or vendor/project material, not peer reviewed. Several are by the authors of the tool being measured.

## 1. Where the time goes in one agent step

### Takeaway
In research agents the model dominates (about 80-96% of latency); screenshots and actions are about 1-2%. On real iPhones the tool layer is far from free: settle waits of 6-11 s per tap have been measured.

### Cited Findings
- Desktop, share of task time. GTA1: screenshot 0.36%, action 0.7%, planning 74.59%, judging 22.53%, grounding 1.82%. Agent S2: screenshot 1.72%, action 1.61%, planning 53.47%, reflection 33.56%, retrieval 3.08%, grounding 3.91%. Later steps can take 3x longer than early ones because history grows. Best agents take 2.7-4.3x more steps than needed. OSWorld, 39-task subset for the breakdown. — [OSWorld-Human](https://arxiv.org/abs/2506.16042)
- Android, fully on-device: two-step tasks take 26.1-32.5 s and complex ones up to 95.2 s on a flagship with NPU, at least 79.6% of it model inference. — [BlinkAgent](https://arxiv.org/abs/2612.26032)
- Galaxy S24 with a 2B VLM: planning takes tens of seconds per step; taps and transitions typically 1-2 s; perception and UI operations are a small fraction. — [MobileExplorer](https://arxiv.org/abs/2605.26546)
- DroidPrefill cuts per-step latency from 34.8 s to 5.2 s (-85%) against an autoregressive T3A+ baseline on a phone NPU. — [DroidPrefill](https://arxiv.org/abs/2611.20772)
- Cloud-model Android harness "Flash" mode: typically 3-5 s per step (vendor claim). — [Google Artemis README](https://github.com/google/artemis)
- Real iPhone 14 Pro (iOS 26.0, USB), 12 scripted steps in Settings, summed reaction time: mobile-mcp 60 s, Appium 62 s, looktap CLI 63 s, Appium MCP 85 s, looktap MCP 90 s. The settle wait on the real iPhone took 6-11 s per tap because XCUITest is slow to report a stable screen. On the iOS simulator the same class of 8 steps took 4.5-24 s in total across tools. — [looktap](https://arxiv.org/abs/2612.31436)
- Screen read on an Android emulator: 108 ms with a persistent UiAutomation helper vs 1.6-5.6 s for other tools, which wait for UI idle. — [looktap](https://arxiv.org/abs/2612.31436)
- iPhone 13 over USB: `/source` 0.08-0.135 s (custom XCTest runner) vs about 0.7 s (agent-device); tap+settle 1.0 s vs 2.8-3.3 s; label tap with observed delta 1.7-2.1 s vs 4.2 s with WDA. The custom runner uses private XCTest APIs and skips the quiescence wait. — [iphone-use PR 142](https://github.com/leeguooooo/iphone-use/pull/142)
- Appium documents that page source requires a full accessibility snapshot with all attributes resolved, which is expensive. — [Appium WDA slowness](https://appium.github.io/appium-xcuitest-driver/latest/troubleshooting/wda-slowness/)
- A project report says iOS 26 accessibility queries can time out while screenshots still work. — [mobile-mcp issue 470](https://github.com/mobile-next/mobile-mcp/issues/470)

### Inferences
- With a cloud model of a few seconds per call, a naive iOS loop (6-11 s settle) would be dominated by the device, not the model. Measure both on the target phone before optimizing the model side.
- Keeping one long-lived runner connection and ending the wait on tree stability (with a timeout cap) is the obvious fix.

### Gaps
- No published per-step breakdown (capture / tree / TTFT / generation / action / settle) for an LLM agent on a physical iPhone.
- No mobile TTFT vs generation split for cloud models.
- Nothing measured for iOS 27.

## 2. Perception: accessibility tree, screenshot, or both

### Takeaway
On iOS, adding the tree to the screenshot helps strong models a lot and hurts small ones when it is verbose. Compact, pruned encodings are what make the tree affordable.

### Cited Findings
- iOSWorld (133 tasks, 26 apps, iOS simulator), vision-only vs vision+XML: Claude Opus 4.6 26% to 52%; Sonnet 4.6 29% to 47%; GPT-5.4 20% to 40%; GPT-5.4 Mini 26% to 16%; Qwen3.5-35B-A3B 13% to 11%. XML adds about 3,100 tokens per step. Gemini 3 Flash, vision-only, was most step-efficient (21 steps/task vs 42-45). — [iOSWorld](https://arxiv.org/abs/2606.09764)
- iOSWorld's encoding: XCUITest tree filtered to visible interactive elements, max 200 elements and depth 15; per element type, name, label, value, center coordinates (0-1000), accessibility identifier. XML mode also added tap-by-identifier and launch-by-bundle-id, so the gain mixes perception and action-space effects. — [iOSWorld](https://arxiv.org/abs/2606.09764)
- looktap prints one row per visible element (ref, type, frame, label, value), drops grouping containers, collapses the keyboard to one row; about 1 KB per screen. One Settings screen read: 690 B vs 4-8 KB (mobile-mcp, Maestro, ios-simulator-mcp) and 41-101 KB (Appium, Appium MCP). — [looktap](https://arxiv.org/abs/2612.31436)
- agent-device: interactive-only snapshots with refs, off-screen items collapsed into summaries, and `diff snapshot` for structural diffs. — [agent-device snapshot docs](https://github.com/callstackincubator/agent-device/blob/main/website/docs/docs/snapshots.md)
- A11y-Compressor (modal detection, redundancy removal, semantic regions): input tokens to 22% of the linearized tree (about 3,500 or fewer), success +5.1 pts; absolute success stays low (0.207) on OSWorld. — [A11y-Compressor](https://arxiv.org/abs/2605.00551)
- Accessibility trees do not cover custom-drawn views, games, canvases and some web content. — [looktap](https://arxiv.org/abs/2612.31436); [mobile-use README](https://github.com/minitap-ai/mobile-use)
- Of the AndroidWorld leaderboard's perfect entries, most use screenshot + a11y tree; one (AGI-0) uses screenshot only. — [AndroidWorld leaderboard sheet](https://docs.google.com/spreadsheets/d/1cchzP9dlTZ3WXQTfYNhh3avxoLipqHN75v1Tb86uhHo/edit?gid=0)

### Inferences
- For a free or small model: send a compact tree (about 0.2-1k tokens) and a diff after actions, not raw XML. Request a screenshot only when the tree is poor or a check fails.

### Gaps
- No controlled mobile study that compares tree / screenshot / both on success, tokens and latency together with a compact encoding.
- No measured success effect of UI diffs.

## 3. Fewer model calls

### Takeaway
Delegating a subgoal to a cheap selector or generating a program from app memory cuts calls 3-16x in published work. Clean ablations of "several actions per model call" on mobile were not found.

### Cited Findings
- ScopeAct: the VLM writes subgoals with completion criteria; a decision model picks actions from tree-derived candidates until a stall or a final check. 96.3% vs Minitap 92.8% and MobileWorld PE 91.4% (extended budget), 98 s/task, $0.104/task, 5.3 VLM calls and 18.0 selector requests per task. Models: GPT-6.1 Sol plus the GPT-6 Luna Decisions API (paid). Replacing the selector with self-hosted Qwen3.5-9B gives 89.9% (57.8% at the official action limit). — [ScopeAct](https://arxiv.org/abs/2609.30186)
- ActionEngine: a crawler builds a state-machine memory of the app; one planning call emits a program; reactive fallback repairs failures. 655 WebArena tasks: 91.2% (+8.5 pts over Claude Code), latency 3.2x lower, cost 8x lower. — [ActionEngine](https://arxiv.org/abs/2602.20502)
- ExecDroid's table puts ActionEngine at 81.9% on AndroidWorld, below DroidRun (91.4%), so the web result does not transfer directly. — [ExecDroid](https://arxiv.org/abs/2612.36465)
- Qwen-UI-Agent emits batched actions in one turn; batched actions are 39.6% and 41.6% of its actions on OSWorld-Verified and OSWorld-v2. No batching ablation was found in the passages read. — [Qwen-UI-Agent](https://arxiv.org/abs/2607.28227)
- OSWorld-Human proposes grouping actions taken from one observation to reduce LLM calls; it defines the metric but the passages read give no agent speedup from it. — [OSWorld-Human](https://arxiv.org/abs/2506.16042)
- Hybrid GUI + shortcuts (APIs, deep links, RPA scripts): up to 68.3% success and 39% more efficient than GUI-only (139 tasks, 11 apps). — [MAS-Bench](https://arxiv.org/abs/2509.06477)
- iOSWorld: structured per-app MCP tools raised Qwen3.5's pass rate from 12.8% to 24.8%. — [iOSWorld](https://arxiv.org/abs/2606.09764)
- One call can carry several steps (`run`) and actions return the new screen (`--ls`). Call count differed by more than 3x between tools while per-call latency differences were mostly under 1 s. Agent time there is modelled (2 s per call), not measured with an LLM. — [looktap](https://arxiv.org/abs/2612.31436)
- Speculation on the GUI side: Eidolon drafts the next action from screenshot+history before thinking ends and runs it in a forked desktop (1.44x per step). It needs an isolated, forkable environment. — [Eidolon](https://arxiv.org/abs/2612.21689)
- For transient events, pre-compiling a conditional policy tree during idle time raised success from 0.50 to 0.79 in a timed window with no wrong actions; it only works when branches can be enumerated. — [AAPT](https://arxiv.org/abs/2607.28399)

### Inferences
- Desktop-fork style speculation cannot be used on a real phone (no fork, no rollback). On a phone, speculate only on computation (next-step prefill) or read-only, reversible actions.
- MobileExplorer-style probing taps real UI and relies on rollback, which is risky in messaging or payment apps.

### Gaps
- No mobile ablation isolating multi-action output (latency and success).
- No measured mobile study of code-as-action on iOS.

## 4. Memory of past runs: replay and repair

### Takeaway
Replay is very fast but blind replay is unreliable; per-step state checks, verification before storing, and model fallback are what keep success near the base agent. Automatic repair of stale scripts is still weak.

### Cited Findings
- PreAct: compiles a successful run into a state machine; checks the screen before every action and hands back to the agent on mismatch; 8.5-13x faster with no per-step LLM calls; stores a program only if a clean re-run passes an independent evaluator (+1.75 to 2.6 tasks per benchmark; without the gate faulty programs accumulate). Code: github.com/19PINE-AI/PreAct. — [PreAct](https://arxiv.org/abs/2606.17929)
- ExecDroid (AndroidWorld, Pixel 6 emulator): 88.8% with AEPs; latency -83% and tokens -99% vs DroidRun; -28.7% latency vs ActionEngine. Ablation: open-loop replay 14.7%; without reflexive execution 54.3%; without error-driven evolution 79.3%. With a 2B model for retrieval/instantiation: 81.3%. — [ExecDroid](https://arxiv.org/abs/2612.36465)
- SkillDroid (150 rounds, instruction variation and perturbations): 85.3% success (+23 pts over stateless baseline), 49% fewer LLM calls, replay 100% over 79 rounds at 2.4x speed. — [SkillDroid](https://arxiv.org/abs/2604.14872). ExecDroid measures SkillDroid template-only execution at 39.7% on AndroidWorld, a conflicting picture. — [ExecDroid](https://arxiv.org/abs/2612.36465)
- DeltaReplay (decide per step: replay, re-ground, or discard): success +up to 10.3 pts (AndroidWorld) and +25.0 pts (SPA-Bench). Same-template tasks: 63.6% to 86.4%, latency per step 21.7 s to 9.3 s, 1.00 model calls per step vs 2.11. Verbatim replay without checks: 9.1%. Success is judged by an LLM. — [DeltaReplay](https://arxiv.org/abs/2610.11707)
- Graph-text templates: replay success 93-98%, overall success slightly below base (e.g. 59.1% to 57.7%), tokens about -80%, speedup 1.2-1.9x on AndroidWorld rows and up to 3.6x on real devices. — [Reuse, Rewrite, or Reject](https://arxiv.org/abs/2610.31712)
- agent-device: `.ad` scripts record role, label, ancestry and sibling order; replay stops before acting if the resolved element's identity differs and returns a divergence report with a resume point. Maestro YAML also runs. — [Callstack blog](https://www.callstack.com/blog/3-minutes-with-an-agent-9-seconds-on-replay)
- Same source, repair study (36 trials, iOS test app on simulator): only 10/36 valid hands-off repairs (Haiku class 0/18, Sonnet class 10/18), although 22/36 passed automated checks. Under high host load the identity check false-fired in about 1 of 5 replays. — [Callstack blog](https://www.callstack.com/blog/3-minutes-with-an-agent-9-seconds-on-replay)
- App-structure memory (crawl the app into a state machine) is more composable than per-task trajectories. — [ActionEngine](https://arxiv.org/abs/2602.20502)
- A knowledge graph with mined action groups: up to +19.6% on AndroidWorld over UI-TARS-7B, 6x lower token cost than GPT-4o, 2.8 s average latency. — [Executable Agentic Memory](https://arxiv.org/abs/2605.12294)

### Inferences
- Repair by "re-run the model from the failed step and record again" is safer than letting a model edit the script.
- Never replay an irreversible step (send, pay, delete) without re-checking its parameters against the current task.

### Gaps
- MobileGPT, AppAgentX, muscle-mem, workflow-use and Agent Workflow Memory primary numbers were not re-read. AWM is web-only and reports success/step gains, not wall-clock. — [AWM](https://icml.cc/virtual/2025/poster/45496)
- No study of replay survival across real App Store app updates over weeks.

## 5. Model routing, streaming, prompt caching

### Takeaway
The decision role needs the strongest model; side roles can be cheap. A weak-proposes/strong-reviews split has measured savings; streaming-first-action has no GUI-agent measurement.

### Cited Findings
- Minitap routing study (AndroidWorld, 90 tasks): all frontier 78.9% at $1.26/task; all non-decision agents on Qwen3-VL-8B 79.4% at $1.12; decision agent downgraded too: 10.0% at $0.32. — [Minitap paper](https://arxiv.org/abs/2602.07787)
- The same paper found no study of per-role model mixes for mobile GUI agents before its own, and none per step for mobile. A non-GUI per-step router reports 72% lower cost at 97.3% of frontier quality. — [Minitap paper](https://arxiv.org/abs/2602.07787)
- HybridSpec-CUA: weak model proposes, pre-execution checks hold calls with explicit irreversible-risk indicators, strong model reviews at boundaries: -87.8% strong tokens, -2.24 score, 1.27x speed (OSWorld 2.0). — [HybridSpec](https://arxiv.org/abs/2612.00870)
- Prompt caching over 500+ agent sessions: cost -41 to -80%, TTFT -13 to -31%; keep dynamic content at the end; caching everything can raise latency. — [Don't Break the Cache](https://arxiv.org/abs/2601.06007)
- Executing a tool call as soon as its JSON closes: up to 15% lower p50 tool-call latency (serving-system study, not GUI; search summary only). — [Sutradhara](https://arxiv.org/abs/2601.12967)
- Predicting the action directly instead of generating text: 2.55 to 0.93 s on AndroidControl-v2 (2.7x) with +4.8 pts action accuracy. Needs a custom-trained model. — [GUI-PRISM](https://arxiv.org/abs/2611.32097)

### Inferences
- For streaming: order the output schema so the action comes first and rationale last (or not at all), and dispatch when the action object closes. Test on your own stack.
- "Small first, large on failure" is only safe when failure is cheaply detectable and the small model's actions are reversible.

### Gaps
- No mobile measurement of small-first escalation triggered by verification failure.
- No measurement of early action dispatch from partial output in a GUI agent.

## 6. Best mobile agents and reusable open source

### Takeaway
AndroidWorld is saturated and closed to new entries (Nov 2026). The only native-iOS benchmark with published numbers found, iOSWorld, tops out at 52% with 2026 spring-era models. Reusable iOS pieces exist mostly in the driver layer.

### Cited Findings
- AndroidWorld leaderboard archived Nov 2026. 100% pass@1 (1 trial): FluizAI (closed), Kirk Engine (closed), MobileRun (open, GPT-6 Astra), AGI-0 (closed), agent-qa (open, gpt-6-sol). Then Artemis 99.1% (open, Gemini 3.7 Flash + Robotics ER 2), Qalion 99.1% (closed, Claude Haiku 5.5), Finalrun 97.4%, Midscene 93.1% (Gemini-3.5-Flash, screenshot; pass@3 97.41), mobile-use 91.4%. — [leaderboard sheet](https://docs.google.com/spreadsheets/d/1cchzP9dlTZ3WXQTfYNhh3avxoLipqHN75v1Tb86uhHo/edit?gid=0)
- Minitap held-out seeds: pass@3 100.0%, pass^3 94.0%, mean 98.0%. Five-role architecture plus deterministic nodes. Initial system median time 281 s/task vs 137 s for a single agent. — [Minitap paper](https://arxiv.org/abs/2602.07787)
- MobileWorld (201 tasks, 20 apps): at release best framework 51.7%, best end-to-end model 20.9%. — [MobileWorld](https://arxiv.org/abs/2512.19432). Later: Qwen-UI-Agent reports 82.1% (vendor), GUI-Owl-1.5 46.8. — [Qwen-UI-Agent](https://arxiv.org/abs/2607.28227), [Mobile-Agent-v3.5](https://arxiv.org/abs/2602.16855)
- iOSWorld: best 52% overall, 37% multi-app (Claude Opus 4.6, vision+XML). Benchmark, apps and code released at iosworld.io. — [iOSWorld](https://arxiv.org/abs/2606.09764)
- UINavBench (116 tasks, 36 real iOS apps): authors' 8B online-RL agents beat Gemini-3.5-Flash and tie Gemini-3.1-Pro. — [UINav online RL](https://arxiv.org/abs/2610.39264)

Reusable projects:

| Project | License | iOS status | Source |
|---|---|---|---|
| agent-device (driver, refs, diff, replay, MCP) | MIT | Simulator and physical (XCTest) | [repo](https://github.com/callstackincubator/agent-device) |
| looktap (compact screen CLI/MCP, own XCUITest runner; free Apple ID works, re-signed every 7 days) | AGPL-3.0 | Simulator and real iPhone | [paper](https://arxiv.org/abs/2612.31436) |
| Mobilerun framework | MIT | iPhone via `mobilerun-ios` | [repo](https://github.com/droidrun/mobilerun) |
| mobilerun-ios bridge | Binaries only; source private | Real iPhone | [releases repo](https://github.com/droidrun/mobilerun-ios-releases) |
| Midscene | MIT | Simulator and device via WDA; has an iOS Mirroring community add-on | [repo](https://github.com/web-infra-dev/midscene) |
| Open-AutoGLM (includes 9B phone model) | Apache-2.0 (repo) | WDA setup guide | [repo](https://github.com/zai-org/Open-AutoGLM) |
| mobile-use (Minitap) | Apache-2.0 | README says Android or iOS; a PyPI page (2.9.2) says physical iOS not yet supported | [repo](https://github.com/minitap-ai/mobile-use), [PyPI](https://pypi.org/project/minitap-mobile-use/2.9.2/) |
| Google Artemis | Apache-2.0 | Android only; iOS on roadmap | [repo](https://github.com/google/artemis) |
| Mobile-Agent | MIT | README says iOS not supported for now | [repo](https://github.com/X-PLUG/MobileAgent/tree/main/Mobile-Agent-v3.5) |

### Inferences
- A practical stack: agent-device (MIT) or a looktap-style runner for the device layer (AGPL has copyleft obligations), with Minitap/Artemis-style verification logic ported from Apache-2.0 code.
- AndroidWorld scores no longer separate agents and say little about iOS.

### Gaps
- No AndroidLab 2026 results were searched or found.
- Time per task is not published for most leaderboard entries.
- Model weight licenses were not checked. Licenses of iphone-use, ExecDroid and PreAct code were not checked.

## 7. Verification, loop avoidance, knowing when done

### Takeaway
Cheap deterministic checks (read back typed text, compare screen state, detect repeated states, require device evidence before "done") are what the top systems use; the gain is mostly from the combination.

### Cited Findings
- Minitap mechanisms: read typed text back from the device, verify the goal on device evidence (unmet requirement triggers at most 2 replans; 43 triggers in 232 runs), detect repeated failures and recurring screens. Together +11.7 pts over a single agent; no single mechanism significant on its own. Removing role decomposition: -26.1 pts on AndroidWorld (not significant on MobileMiniWoB++). — [Minitap paper](https://arxiv.org/abs/2602.07787)
- VLAA-GUI (desktop): completion verifier over UI-observable criteria plus a loop breaker; loop breaker nearly halves wasted steps for loop-prone models; porting the mechanisms to CoAct-1 gave over +5 pts (to 70.3%). — [VLAA-GUI](https://arxiv.org/abs/2604.21375)
- Tools report false success: e.g. Appium terminateApp reported success while the app kept running (10/10 via Appium MCP on the emulator). looktap reads fields back and treats covered targets and system alerts explicitly. — [looktap](https://arxiv.org/abs/2612.31436)
- Per-step expected-state predicate plus store-time re-run catches "replayed to the end but task not done". — [PreAct](https://arxiv.org/abs/2606.17929)
- "Screenshots are not state": after a lost save response, a read-back/settle/reconcile commit protocol with a lease gave 23/32 verified commits and 0/32 duplicates vs 8/32 and 8/32 (scripted); with LLM agents duplicates fell 8/32 to 0/32. Web apps in Docker. — [COMMITJIT](https://arxiv.org/abs/2611.39728)
- Settle-and-return removes the "observe mid-animation, observe again" cycle. — [Callstack blog](https://www.callstack.com/blog/3-minutes-with-an-agent-9-seconds-on-replay)

### Inferences
- Minimum loop: after each action compare a tree hash/diff; no change after N tries or a revisited state triggers a strategy change; "done" needs a re-read of the end state.
- For send/pay/create actions, never retry on an ambiguous result without first reading back (sent folder, transaction list).

### Gaps
- No mobile ablation with latency cost per verification mechanism.

## 8. Safety for a fully autonomous phone agent

### Takeaway
Current agents follow on-screen injections often (23-67% in mobile benchmarks), and model-based action guards are only moderately accurate on independent data (F1 about 0.63-0.72 on MobileRisk). Autonomy without prompts needs architectural limits on what an action may do, not only a classifier.

### Cited Findings
- Mobile injection via ordinary user-generated content: attack success 23-30% on five VLM agents (1,111 samples, 10 apps); realism did not correlate with success. — [MIRAGE](https://arxiv.org/abs/2605.28116)
- A screenshot-injection classifier in the same work blocked 58.7% of attacks and flagged 36.5% of clean screenshots; raising the threshold barely helped (47.2% / 33.3%). — [MIRAGE](https://arxiv.org/abs/2605.28116)
- 142 risk tasks on real Android apps, six agents: attack success 40.4-66.9%. — [MobileWorldSafety](https://arxiv.org/abs/2608.17659)
- Injection shown only during agent interaction: 82.5% planning and 75.0% execution hijack on GPT-4o. A provenance-labelling prompt cut attack success from 75% / 62.5% to 7.1% / 12.5% (40 tasks, authors' own non-adaptive attack). — [Agent-only injection](https://arxiv.org/abs/2510.07809)
- Plan-before-reading isolation (CaMeL for computer use, NOVA): control-flow integrity against instruction injection; keeps up to 57% of frontier-model performance on OSWorld, improves small open models by up to 19%. Still open to "branch steering". — [CaMeLs can use computers too](https://arxiv.org/abs/2601.09923)
- Branch steering succeeds 90.5% vs ReAct and 87.8% vs CaMeL-NOVA; COBRA (trusted branching plan plus ahead-of-time limits on parameters and destinations per branch) reports 0% attack success with 97% benign utility on the authors' STEER-Bench. — [COBRA](https://arxiv.org/abs/2610.03089)
- SeerGuard, pre-execution action risk on MobileRisk: accuracy 0.696, precision 0.664, recall 0.794, F1 0.723. — [SeerGuard](https://arxiv.org/abs/2607.15550)
- NebulaGuard (2B guard): action-risk F1 0.979 and 85.3% completion on its own trajectory benchmark, +874 ms (18.1% of end-to-end latency); on the external MobileRisk set only accuracy 0.583, precision 0.566, recall 0.716, F1 0.632. General LLM judges on its own benchmark reached about 9-10% completion rate (heavy over-blocking). — [NebulaGuard](https://arxiv.org/abs/2612.27884)
- Irreversibility-aware holding of risky calls before execution is used to keep speculation safe (explicit indicators, then strong-model review). — [HybridSpec](https://arxiv.org/abs/2612.00870)

### Inferences
Recommended design without per-step questions:
1. Derive a capability list from the user's instruction before reading any screen: allowed apps, recipients, amounts, whether send/pay/delete is permitted at all.
2. Deterministic gate on the resolved element (label, role, app bundle) for send / pay / buy / delete / post / permission / account actions; outside the capability list, block and report rather than ask.
3. Screen text is data: label provenance in the prompt (helps, not sufficient).
4. Re-read parameters immediately before committing and read back afterwards; no blind retry.
5. Use a model guard only as an extra signal; its recall of roughly 0.7-0.8 means it cannot be the only barrier.
6. A conservative default for a free fully autonomous agent: no payments at all, and no action whose target was introduced only by screen content.

A consequence to state to the user: no published design makes a fully autonomous phone agent safe against injection while keeping full capability. Residual risk of wrong sends or deletions remains.

### Gaps
- No end-to-end evaluation of a capability-gate design on mobile (COBRA and CaMeL-NOVA are desktop/web).
- No measured rate of harmful irreversible actions in benign everyday iPhone use.
- No defense tested against adaptive attackers on iOS.
