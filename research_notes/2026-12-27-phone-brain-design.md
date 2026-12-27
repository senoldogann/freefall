# The brain on the phone (design, 2026-12-27)

Sources: main `77eeb8cc6415b0f935e01e325f0d199966739c0d`, PLAN Now 6c–d, `2026-12-27-without-a-computer.md`.
No code or phone test yet. Lines 1–5 of the plan, 6a and 6b must pass first. The pages for pairing and the developer image are not written yet.

## What moves

Paths below are in `mac/src`. A file being compiled for iOS does not prove that the app runs it.

| Files | What to keep or change |
|---|---|
| `core/*` (especially `job::Job::next/picked_up`, `ledger::settled`, `guard::rule`) | Keep rules and data types. |
| `jobs.rs::Runner::go_on/watch`, `ports.rs::Mind` | Keep runner; use one app-owned executor and durable store for supported actions. |
| `agent.rs::Agent::run`, `agent/*`, `abilities/mod.rs::known` | Keep planning and recognition; capabilities depend on the approved device adapter. `ios/Reflex` and `Hands.carryOut` already handle local requests. |
| `consent.rs::Consent::find`, `consent::decide`, `handover.rs::look/listen` | Keep decisions; app presents the question. No answer or unknown verdict means wait. |
| `keeper.rs::Keeper::hear/learn/tick`, `memory.rs::learn`, `teacher.rs::learn` | Keep memory/habit logic; cancel work on suspension and keep only approved data. |
| `store.rs::Shelf::replace`, `seal.rs` | Keep one sealed store per kind; use protected app files. |
| `brain.rs::Brain::start/fill_in`, `brain/chat.rs::Chat::ask`, `brains.rs::Brains::obey` | Change provider and key access. Both current Claude choices start `brain/claude.rs::ClaudeCode::start_with` on Mac. |
| `serve.rs::serve`, `serve/{shift,work,ahead,talk,heed}.rs` | Move job/progress/stop responsibilities into app lifecycle, not the always-running Mac loop. |
| `serve/{known,remember,tell,appointment}.rs` | Use the same recognition, data and reminders; replace Mac callbacks with app state. |
| `serve/{afar,asleep,membership}.rs`, `awake`, `bell`, `control`, `setup`, `main`, `bin/lab` | Mac only: daemon, discovery, sign-in, installation and command-line tasks. |
| `way,remote,neighbour,companion,bridge,afar,alone,phone,ax,front,aside,clipboard,watch` | Existing device/transport adapters; main owns their separate design and proof. |
| `picture::small`, `log::start`, `web::Searcher::new` | Keep image transform for approved data. Adapt diagnostics; search currently depends on CLI, so it needs separate work. |

## The hands: what presses and reads is there already

On mobile data the Mac does not touch the phone today. It sends one `BridgeOp` after the other to the app, the app hands each to the tunnel
(`ios/App/OwnWay.swift`, `sendProviderMessage`; `RouteProvider.handleAppMessage`, `.work(op)`), and the engine there does it and answers
with one `BridgeReply` (`route/src/lib.rs`, `fulfil`; `mac/src/alone.rs`, `perform`). On the Mac's side `BridgeDevice` (`mac/src/bridge.rs`) is a
whole `Device`, and the agent does not know that the phone is far away.

So the agent in the app needs no hands of its own: it runs over the same `BridgeDevice`, and what takes its calls out of the `Pump` gives them to
`OwnWay` in place of the line to the Mac. Nothing changes in the engine, in the tunnel or in the form of the messages, and the way over the
internet between a step and the next falls away. What a step costs then is a message to the tunnel and the work itself: 61 to 208 ms for a page
(2026-12-26-own-way.md). Pages without their secrets and pictures go through this message today, so its size is not the question.

What is open, and belongs into trial 1 because it can end the plan:

- **Is the app awake while another app is in front?** Today it only has to pass messages on, and iOS puts it to sleep 25 to 30 s after it has left the
  screen. With the agent in it every thought happens in that time. A request takes 0.1 to 7 s and fits; a job of minutes does not without continued
  processing.
- **An answer that nobody hears.** If the app is put to sleep or ended while the engine presses, the press happens and its answer is lost. For the
  ledger that is "intended, effect unknown", as with a line that breaks today: it looks for the proof and does not press again.
- **A question to the owner** comes from the app itself then, and is there without the Mac.

## Where it runs and who thinks

Today `ios/project.yml` links the route library to the extension, not the main app; `route/Cargo.toml` depends on the Rust crate.
PLAN N1 records phone-side hands with Mac-side thinking. The app should own its jobs, model and consent, not host them in
a packet tunnel ([Apple TN3120](https://developer.apple.com/documentation/technotes/tn3120-expected-use-cases-for-network-extension-packet-tunnel-providers)).
For network status, `OwnWay.ask/refresh` and `RouteProvider.handleAppMessage` exchange fresh replies.
Apple's [message API](https://developer.apple.com/documentation/networkextension/netunnelprovidersession/sendprovidermessage(_:responsehandler:))
documents failure/nil replies but no numeric payload cap or latency promise was found. Count bytes and times; never equate cached
status with readiness. The app can be suspended while the provider runs. A finite task started by the owner may ask for
[continued processing](https://developer.apple.com/documentation/backgroundtasks/performing-long-running-tasks-on-ios-and-ipados);
it can expire or be canceled. There is no cleanup callback promised on app-switcher termination and no guaranteed wake on schedule.

Main reports (private branch `feat/standalone`, not independently read): `brain/direct.rs` has `ask/next_line/whole`, streaming,
cancellation, schema and instruction cache, using optional Anthropic library. Mock-server tests covered success and errors;
a bad key was refused; a valid key has never been tried. Newer Rust was needed. Bring that file in as its own PR.
Keep the key on-device, no plan credential copied, no automatic paid fallback. Measure the documented
[Ask Claude intent](https://support.claude.com/en/articles/10263469-use-claude-app-intents-shortcuts-and-widgets-on-ios)
for returned text, supported integration, latency and actual cost before choosing it.
Without a key, local actions remain; tell the owner when thinking/search is unavailable. Add search only via a supported service
after consent and an agreed budget. Use [token usage](https://platform.claude.com/docs/en/build-with-claude/token-counting) and
[prices](https://platform.claude.com/docs/en/about-claude/pricing): record input, output, cache read/write tokens and search calls,
multiply by the selected model's rates and sum across planner/judge/search. Show measured median cost and last-word-to-result;
do not infer the subscription price or claim a cost before measurements.

## What survives a stop

One executor per job; never retry implicitly on both Mac and phone. In `mac/tests/jobs.rs`, `torment/run` simulate disk writes
and stops and `flaws` checks duplicates, false results and uncertainty. This is not a real iPhone termination test.

| When it ends | What is saved and what happens on reopening | Existing coverage |
|---|---|---|
| Before intention | `again` saves begun job; no step saved. `Job::picked_up` resumes waiting part. | `a_long_note_is_written_once` synthetic faults. |
| Intention saved, effect not yet known | `Book::intend/intend_order/write` saves Intended. This proves neither execution nor absence. | Same, and `a_note_becomes_reminders` synthetic local orders. |
| After effect, before settlement | Still possibly Intended. `try_part` reconciles original receipt/proof; unknown means pause, not repeat. | Same harness checks independent effect counts; actual device proof open. |
| Settlement saved, not announced | `Book::settle`: Confirmed differs from Pressed, Unknown and Absent. `go_on` saves `end` before `Crew::conclude`. | `live_and_learn` reads terminal result; `a_job_on_the_disk_is_the_same_job` tests file round-trip. |
| Announced | Same terminal result can be shown again; no durable UI acknowledgement. | No exact-once presentation test. |
| App-local receipt / plan | `Orders.outcome/keep` retains pending/result receipts; require successful persistence before any effect (task 20 separate). `Plans::begin` saves advancement before `keep_appointment`; a due reminder is not proof of completed work. | `a_note_becomes_reminders` checks synthetic orders, `schedule::work_comes_due_once` checks due calculation; no physical lock or crash test at reminder→job. |

## Protection and lock

Today `KeptFile.put` uses Class C and backup exclusion, existing transport `Key.save/Known.keep` uses AfterFirstUnlockThisDeviceOnly.

| Choice | Planned job and lock midway | Simple alarm while locked / privacy |
|---|---|---|
| Complete (A) / WhenUnlockedThisDeviceOnly | General jobs wait for owner-unlocked foreground; unknown effect remains pending. | Existing OS-managed alarm can ring. A new locked-phone alarm request is unproved; use only authorized AlarmKit if supported, otherwise wait. Least locked-state data access. |
| CompleteUntilFirstUserAuthentication (C) / AfterFirstUnlockThisDeviceOnly | Data may be readable after relock, but iOS does not promise CPU or timely work. | Same local alarm option; more private data and credential access while locked, without proving consent. |

Recommended: A and WhenUnlocked for agent files/key and separately selected credential. It has a price the owner has to agree to: what he planned
is done today on a locked phone too (PLAN, F5), and with A it waits until he opens it. Keep the existing transport protection, not a second file key.
Seal `jobs.sealed`, `plans.sealed`, `habits.sealed`, `facts.sealed`, `maps.sealed`, `usage.sealed` as needed, with protected temporary files; private settings/brain files and backup exclusion.
Do not copy into `LastSeen` cache or widget/log. An existing OS-managed alarm can ring without the agent.
Lock/protected data refusal stops new effects; close stores and release cached plaintext/key. Reopen exact state, not a new key.
[Apple files](https://developer.apple.com/documentation/uikit/encrypting-your-app-s-files),
[keychain](https://developer.apple.com/documentation/security/restricting-keychain-item-accessibility).

## Two trials and order

1. On a real phone with debugger detached, read dummy blue-7, append marker into disposable local sink (append every invocation,
   no dedup), reread count. Baseline, lock 5/10 min during step 2, separate synthetic stops at the five boundaries above;
   distinguish observed OS termination from force-quit. Count effects, false successes, pauses, resume time and protected-state refusal.
   No duplicates, no false success, no effect while locked, one proved result or honest uncertainty. Otherwise stop.
2. Same baseline/candidate, one hour of dummy facts, habit/plan and edits. Measure app and extension own physical footprint
   separately (MiB start, intervals, peak, pressure/restarts, `Route/Diary.megabytes` is extension only), reopen under lock/after unlock;
   counts/checksum/next ID unchanged, no replacement key. Stop for loss, unsafe resume, locked access or repeated pressure exits.

PRs after the gates: (1) app-target fixture runner + existing ledger and protected receipt store, trial 1 (`ios/project.yml`,
`FreefallApp.swift`, test-only host, `KeptFile.swift`, `ios/Tests/PhoneJobTrialTests.swift`, existing `mac/tests/jobs.rs`);
(2) protected memory shelves and trial 2; (3) direct provider with verified returned text, budget, cancellation, no key/offline;
(4) supported habits/plans/jobs/memory UI, tests for reopen/edit/delete and due reminder; (5) onboarding with fresh checks.
Regress Mac behavior and time-to-right-effect at each step. No implementation here.

## The way in (all end-to-end proofs on a never-Mac phone open)

| Page | What is checked; if it fails |
|---|---|
| Sürüm — “Freefall'ın güncel olduğundan emin olalım.” | Launch + build; expired/ineligible TestFlight → update approved build or leave setup. |
| Geliştirici Modu — “Gerekli geliştirici ayarını kontrol edelim.” | Apple documents mode for development, not ordinary TestFlight. No public app-side status check established; offer official instructions if relevant, defer unavailable features. |
| Dışarıda — “İstersen özel ağına bağlan.” | Optional consent, OS connected and fresh status; denied/conflict/stale → off or unknown; local use continues. |
| İzinler — “Yalnızca kullanacağın özellik için izin isteyeceğiz.” | Check `SettingsView.swift::OnPhone.look/allow` and `Hands.swift::Permission` per action; denial/limited → omit unavailable part; mic failure → type instead. |
| Beyin — “Basit istekler telefonda; dış model için ne paylaşılacağını ve ücreti seç.” | Selected recipient, cost consent and returned synthetic answer; missing key, quota, network or wrong answer → local only. |
| İlk deneme — “15 çarpı 23 kaç?” | `Reflex`→`Hands.carryOut(.answer)`: 345, no model/network/other permission. Wrong/no result → offer retry, not ready. Only proves local path. |

Settings on return/reboot are rechecked; no repeating operations. Apple: [TestFlight](https://developer.apple.com/help/app-store-connect/test-a-beta-version/testflight-overview/),
[Developer Mode](https://developer.apple.com/documentation/xcode/enabling-developer-mode-on-a-device),
[privacy](https://developer.apple.com/app-store/review/guidelines/#data-use-and-sharing).
All device measurements, installability, model costs and advanced hands remain unproved by this research.
