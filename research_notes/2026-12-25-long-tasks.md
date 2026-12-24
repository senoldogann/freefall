# long-tasks

Researched 2026-12-25. Every claim names its source; `unclear` means the sources did not settle it.

Keep the one Claude that writes action lines, and put a small job program around it that the Mac service owns: 2 to 6 parts, each one app and one outcome, with named values, needs and a proof. This kind of plan has the best published result on long dependent phone jobs: 68% against 29 to 37% for manager/worker planning, summaries and sliding windows (one paper, 19 tasks). Use it for long jobs only; on short ones it gains little or hurts.

A part counts when code has read its proof on a freshly opened page. Every irreversible step is written to a ledger before the press and never repeated on doubt: when the first try is still on its way, strong models repeat it in 56% of cases. Each part starts with a fresh Claude and a short state block, so context stays small for an hour. Login, CAPTCHA or payment parks the part and calls the owner; afterwards everything is read anew.

Today's code has two gaps that can act twice; close them first. For measuring, all 26 open-source iOSWorld apps compiled here for a real iPhone; installing them is untested.

## Recommendation

BUILD ORDER (fits J1 to J3 in PLAN.md)

0. Close the two gaps that can act twice.
   a) press, enter, touch, hold, open: record the risk before the act. A lost answer counts as 'pressed'.
   b) Give ToApp::Order and FromApp::Did an id. The app keeps the ids it carried out with their results and answers a repeated id from memory. After a timeout, a changing order is asked again with the same id, never 'do it on the screen'. This is the one place where we control both sides and a real key is possible.
1. Test set and baseline with today's agent.
2. J2 core: job file, ledger, resume.
3. J1: part lines, check, runner, proofs.
4. J3: gates and progress.
5. App cards, and habits per part.

LINES CLAUDE MAY WRITE IN ADDITION

part 1 "sıradaki SFO-JFK uçuşunun tarihi, saati, terminali" in "SkyTrip" gives date time terminal
part 2 "{date} için New York tahmini" in "Weather" after 1 gives forecast
part 3 "'NYC Trip Prep' notu: {date} {time} {terminal} {forecast}" in "Notes" after 1 2 proof "NYC Trip Prep" "{terminal}"
part 4 each {guests} "{it} kişisine haber ver" in "QuickChat" after 3 sends
go
keep NAME value of "Label"     (code copies it from the page)
need login|code|captcha|payment|face "what the owner has to do"
ask "question" "option" "option"
stuck missing|way|plan|impossible "why"

Rule in the prompt: use parts only if one app needs what another showed, if something is repeated for several items, or if there is more than one irreversible step. Everything else stays as today and costs no extra call.

ALGORITHM

fulfil(words):
  answer = claude(SYSTEM, words, screen)
  if it does not begin with 'part': run it as today
  job = check(part lines)            # code; errors go back to Claude once
      refuse: unknown app, two apps in one part, circle in 'after', a value nobody gives,
              an irreversible part without proof, more than 8 parts
  save(job); tell the owner the steps; run(job)

run(job):
  reconcile(job)
  while part = next(job):            # needs proven, not parked; same app first; irreversible parts as late as allowed
      orders without the screen of other ready parts run at the same time
      match attempt(job, part):
        proven            -> save values and evidence
        missing(what)     -> insert a part before it, once per part
        wrong_way(why)    -> note it under 'did not work', again with a fresh Claude, at most 2 attempts
        plan_wrong(why)   -> new lines for unproven parts only, at most 2 times per job
        gate(kind)        -> park(job, part, kind)
        lost(phone, Mac, plan limit) -> suspended, costs no attempt, run(job) again when it is back
        impossible(why)   -> failed; parts that need it are skipped, the rest goes on
  audit(job): the owner's requirements against the evidence, one judge call, at most 2 repair parts
  report: done, not done, not sure; every irreversible step by name

attempt(job, part):
  status = running; save             # before anything is touched
  claude = warm spare process; message = state block + page (lines of a habit for this part go first)
  today's loop, at most 12 turns and 4 minutes, every risky control through once()
  same page and line 3 times in 12, or 3 lines without effect, or only 2 pages in 8 lines:
      first time say so, second time wrong_way
  at 'done': prove(part)

prove(part):
  every value it gives is there, copied from a page, and of the right kind
  every ledger entry of this part is confirmed
  leave the form, open the place again, let it settle, read:
      is there -> one settled reading
      is gone  -> two settled readings and the end of the list was seen, else 'not sure'
  the proof text must contain a value or a text of this part
  no such text -> judge says yes/no/unsure with a quote; code checks that the quote is on the page
  not proven -> the same Claude once with what is missing, then a failed attempt

once(kind, target, content):
  key = hash(job, part, item, kind, target, content)      # made by the service
  confirmed -> 'done already at 14:02', no press
  intended, pressed or unknown -> look for it, reading only
  found before the first press -> confirmed, no press
  consent as today; the judge also gets the part's goal and what the ledger already confirmed
  write 'intended' and sync; press once; write 'pressed'
  receipt within 8 s -> confirmed (field empty and the text now stands elsewhere; entry in the list; order number)
  else look at 10, 30 and 90 s -> confirmed, absent or unknown
  absent or unknown -> no second press without the owner's yes; other parts go on

reconcile(job):                       # service start, phone back, after a gate
  entries 'intended' or 'pressed' -> look for them, reading only
  a running part becomes waiting and gets its raw lines as 'done before the break'
  values that change (price, seat, weather, last message) older than 10 min are read again before an irreversible step
  job older than 12 h, or its time has passed -> ask the owner

park(job, part, kind):
  let go of the keyboard (a connected one hides the phone's own); touch nothing; save
  island with alert and one sentence: 'Trendyol giriş istiyor. Girince devam ederim.'
  read the page every second; over when the gate is gone in two settled readings and nothing changed for 4 s,
      or the owner says or taps 'Devam'
  owner away for 3 min -> parts that need neither him nor this one; come back to the gate last
  over -> reconcile, then the part from its beginning with a fresh Claude

STATE BLOCK (aim at 500 tokens; replaces the conversation)
Owner's words. Steps with status and values. This step and what proves it. Never again: confirmed irreversible steps with time. Did not work. About this app: at most 10 lines.

WHERE IT GOES
- core/job.rs and core/ledger.rs as pure functions (parse, check, next, after an event); store.rs keeps them. Shelf replaces files by rename but does not sync; add sync_all for the ledger.
- A runner calls Agent::run once per part: request = state block, words = the owner's words, known = habit lines. Report already returns the raw lines and the last page, which are the evidence and the handover.
- Record starts empty in every run, so 'times' for the consent judge must come from the ledger.
- A consent question in a job does not become 'no' after 45 s; the part is parked. Unsure steps are collected and asked once, with their real contents.
- The owner's messages during a job are added to the requirements, and unproven parts are planned again. 'Never ask the owner' becomes: ask at most twice per job, before anything irreversible, and only what the phone cannot tell.
- Set DISABLE_AUTO_COMPACT=1 and CLAUDE_CODE_RETRY_WATCHDOG=1. With the watchdog, today's 25 s silence limit must not count as an error while usage_limit is reported.

PROGRESS
Send title, steps with status, current step and what is needed. Island: '3/5 · Hava durumu', altitude = 1 - proven/total. Speak three times only: start, owner needed, end.

WHY THESE NUMBERS
- 2 to 6 parts, one app each: the pass rate peaked at six steps, and Artemis plans 2 to 5 phases split by app.
- 12 turns per part: single-app tasks on iOSWorld stop improving after about 20 single actions, and one of our turns carries several.
- Loop limits are minitap's. The waits of 8, 10, 30 and 90 s, the 10 min and the 12 h are my starting values; tune them with experiments 3 and 4.
- Added time: planning once, about one page load per writing part, one judge call at the end. From your measured medians I expect 6 to 10 s for five parts. This is an estimate, not a measurement.

An inference worth testing: for chat apps the new bubble is receipt enough, because the app itself queues and delivers it. Web forms and orders in Safari are the dangerous case, because the page may show nothing while the first try is still on its way.

## Findings

- **On long dependent phone tasks the best published planning structure is a program-like plan with named values, loops and a step pointer.** (likely, measurement, arXiv 2512.10371 (Dec 2025), MobiSys 2026, the plan rests on it)
  AgentProg on AW-Extend (19 Android tasks, over 30 steps on average), Table 2: AgentProg 68.4%, UI-TARS sliding window 36.8%, Mobile-Agent-v3 hierarchical planning 28.9%, M3A step summaries 28.9%. Only M3A shares AgentProg's Gemini 2.5 Pro backbone. The price was time: 2,662 s per solved task against 312 s for UI-TARS, because it calls the model twice per step and lets the model move the step pointer.
  Source: https://arxiv.org/html/2512.10371
- **Checking what is believed against the screen, dropping the history of finished steps, and explicit named values each carry a large share of that gain on long tasks.** (likely, measurement, Dec 2025 / 2026, the plan rests on it)
  Ablations on AW-Extend, starting from 68.4%: without the belief check 35.1%, without pruning finished branches 39.5%, without explicit variables 50.0%.
  Source: https://arxiv.org/html/2512.10371
- **Whether planner and worker should be separate model roles is contested, so separation alone is not a safe reason to add calls.** (unclear, measurement, Oct 2025 ; Oct 2025 ; v2 16 Nov 2026)
  Against: Agent S2 without its hierarchy went from 48.8% to 57.9% on OSWorld with 43.8% fewer model calls and 52.1% less time (Agent S3 paper, Table 2). Surfer 2 switched its Orchestrator off for AndroidWorld and OSWorld after ablations. For: minitap lost 26.1 points [16.7 to 35.6] without decomposition on 90 AndroidWorld tasks, but on short single-screen tasks decomposition changed success by -8.1 [-18.5, +2.4].
  Source: https://arxiv.org/html/2510.02250 ; https://arxiv.org/html/2510.19949 ; https://arxiv.org/html/2602.07787
- **Explicit job state outside the transcript helps long cross-app jobs and can hurt short ones, so it has to be switched on only for long jobs.** (likely, measurement, 1 Jul 2026 ; Aug 2026, the plan rests on it)
  Task-State Representation: MobileWorld 43 to 55% (Qwen3.5-plus) and 49 to 58% (Kimi K2.5); AndroidWorld -3.45 and +3.45. The authors name over-decomposition as a failure. GMA: structured state lifts Qwen3.7-Plus from 49.3 to 54.3%, but GPT-5.6 Sol only from 62.7 to 64.0% with a lower average score (75.9 to 74.0).
  Source: https://arxiv.org/html/2607.00502 ; https://arxiv.org/html/2608.27477
- **Jobs fail in the joints between apps, not inside the apps.** (likely, measurement, 8 Jun 2026, the plan rests on it)
  iOSWorld (133 iOS tasks, screenshot plus accessibility tree): Claude Sonnet 4.6 solves 92.6% of single-app but 35.0% of multi-app tasks; Opus 4.6 81.5% and 36.7%. Of 422 failures 51% ran out of 50 steps, 26% gave up, 23% stopped too early. My own calculation: if only per-app errors multiplied, 92.6% per app would give about 73% on those 60 tasks (4.1 apps on average), not 35%.
  Source: https://arxiv.org/html/2606.09764
- **The gap on dependent iOS jobs can be closed far, but the best published score does not show by which mechanism.** (unclear, community, runs Sep and Oct 2026)
  MobileRun reports 123 of 133 iOSWorld tasks passed (92.5%; 89.5% with the original judge alone) using a standard coding agent, app cards, shared memory, reading saved changes back and 30 minutes per session instead of a step limit. Single tasks took up to 117 actions. The app cards were refined by an agent that read execution traces between evaluation rounds, the models are newer, and the page itself says the comparison does not isolate the harness.
  Source: https://mobilerun.ai/benchmark/method/ ; https://github.com/droidrun/mobile-harness
- **Many actions per model turn is right for success and speed; the present action-line design should stay.** (likely, measurement, Jun 2026 ; commit b475749, 24 Dec 2026 ; 13 May 2026, the plan rests on it)
  OSWorld 2.0: Opus 4.8 with batched actions 20.6% in 103 turns against 18.5% in 190.5 turns with single actions; Opus 4.7 18.2% against 13.9%. phoneshell on a real iPhone measured 4.1 to 6.8 s per turn, about one second of it the phone, and came to the same design: 'let the model express a plan, let the engine execute it with verification, and only return control when reality diverges'. Anthropic advises batches for self-contained actions and against them while exploring or recovering.
  Source: https://arxiv.org/html/2606.29537 ; https://github.com/Blomega/pro-phoneshell (FINDINGS.md, section 9) ; https://claude.com/blog/best-practices-for-computer-and-browser-use-with-claude
- **Parts should be few and coarse: about 2 to 6, one app each, described by outcome and not by taps.** (likely, measurement, May 2026 ; 28 Sep 2026)
  On 36 Terminal-Bench 2 tasks the pass rate rose and then fell with the number of prescribed steps, with the peak at six; a workflow that fixed only the first steps could beat a complete one. Google's Artemis tells its planner to write '2-5 Strategic Phases', to split by app, and to attach checks only where a step is irreversible or serves the final goal.
  Source: https://arxiv.org/html/2605.21516 ; https://github.com/google/artemis (artemis/agents/planner/planner.json, commit 351ca84)
- **Facts needed later must be stored whole and by name, not trusted to the conversation.** (likely, measurement, Jun 2026)
  MemGUI-Agent, same model, 40 memory-heavy phone tasks, first-try success: 5.0% plain, 17.5% with memory actions alone, 40.0% with memory, folded history and self-describing steps. Items keep the complete content, for example the full price, not a reference to it.
  Source: https://arxiv.org/html/2606.19926
- **A model's 'done' proves nothing, and a second model as judge repairs only part of that. Evidence taken from application state works better than looking at the last picture.** (likely, measurement, v3 24 Sep 2026 ; Jul 2026, the plan rests on it)
  VLAA-GUI: with a completion judge false 'done' fell only from 105 to 91 tasks (Sonnet 4.6) and 91.9% of failed tasks still ended with a false 'done'; the judge was worth 2.9 points. StructAgent: a verifier with structured evidence raised recall from 0.67 to 0.81 and F1 from 0.70 to 0.76, and was right in 63% of 100 disagreements against 31% for the picture-only one.
  Source: https://arxiv.org/html/2604.21375 ; https://arxiv.org/html/2607.11388
- **Something seen on an iPhone page is proof; something missing is not.** (likely, community, commit b475749, 24 Dec 2026)
  phoneshell on a real iPhone: one read of a 640-row list returned 631 cells but only 413 switches, without any error. 'A truncated tree can make something look gone; it cannot invent something that is not there.' A batch of deletes that reused positions from before the first delete removed one of the owner's real alarms.
  Source: https://github.com/Blomega/pro-phoneshell (FINDINGS.md, sections 19, 20, 22)
- **Reading back before repeating is enough when the page can show what happened, and not enough while the first attempt is still on its way.** (likely, measurement, Sep 2026, the plan rests on it)
  Limbo, 25,930 graded episodes: frontier models told to act exactly once duplicate 0.5% of writes whose answer was lost, but 56% while the request is still in flight and 74% when it was delivered twice. The authors prove that no policy based only on checking can be exactly-once without a known limit on that delay. Even an hour of waiting reached 84%. In 90% of episodes with a duplicate the agent reported the task as completed.
  Source: https://arxiv.org/html/2609.29095
- **Preventing repeats and being able to continue are two different things: a record written before the act and a look at the real state after a break are both needed.** (likely, measurement, Nov 2026, the plan rests on it)
  Fault injection, 200 crash and replay pairs: 0 repeated effects with the full set against 117 for each simpler setup. With the ledger but without reconciliation, all 100 crashes after the effect stayed unresolved, although nothing was duplicated.
  Source: https://arxiv.org/html/2611.23353
- **The identity of an irreversible step must come from the service, not from Claude, and a ledger does not replace the consent check.** (likely, measurement, Nov 2026, the plan rests on it)
  On recorded AppWorld runs 24.6% [15.6 to 34.4] of continuations after a half-finished block did harm. In a small pilot models gave the same operation a new identifier. One third of the harmful recoveries were deletions or wrong first-time writes, which no repeat check catches.
  Source: https://arxiv.org/html/2611.31554
- **Workflow engines do not solve this for an app's screen. They re-run a step from its start and expect the step to be safe to repeat.** (verified, official, read 25 Dec 2026, the plan rests on it)
  LangGraph: the node 'restarts from the beginning'; side effects before an interrupt must be idempotent; 'After a long interrupt, re-read external state ... Do not assume the pre-pause world is still valid.' Temporal: activities may be executed more than once, and idempotency keys 'are enforced by the service you are calling'. An app on the phone accepts no key (my inference).
  Source: https://docs.langchain.com/oss/python/langgraph/interrupts.md ; https://docs.temporal.io/activity-definition
- **The record of a job belongs outside the model, and for an interrupted part the raw log is the best handover.** (likely, official, read 25 Dec 2026 ; Oct 2026)
  Anthropic, Managed Agents: 'Because the session log sits outside the harness, nothing in the harness needs to survive a crash.' Handoff Debt (724 takeovers per model): the raw trace cut the successor's work by 57 to 59%, structured notes by 20 to 44%, and the raw trace had the highest solve rate for all three models. Our raw log of a part is only a few lines.
  Source: https://www.anthropic.com/engineering/managed-agents ; https://aclanthology.org/2026.emnlp-main.738.pdf
- **Anthropic's long-running harness uses a structured list that starts as 'not done', one item at a time, where the model may only change the status, and advises removing harness pieces one by one to see which carry weight.** (verified, official, 26 Nov 2025 ; 24 Mar 2026)
  Failure modes named: trying everything at once, and declaring victory after partial progress. JSON was changed improperly less often than Markdown. The later post: every component 'encodes an assumption about what the model can't do on its own', and the evaluator 'is worth the cost when the task sits beyond what the current model does reliably solo'.
  Source: https://www.anthropic.com/engineering/effective-harnesses-for-long-running-agents ; https://www.anthropic.com/engineering/harness-design-long-running-apps
- **Claude Code's own compaction cannot keep a small context, so small context has to come from new processes.** (verified, official, read 25 Dec 2026, the plan rests on it)
  claude --help of the installed 2.1.358: '--autocompact <auto|tokens> ... at least 100k tokens'; CLAUDE_CODE_AUTO_COMPACT_WINDOW has the same floor. On a subscription within included usage, -p gets the one-hour prompt cache by itself, so the shared start of the prompt can stay warm during a handover of up to an hour.
  Source: https://code.claude.com/docs/en/env-vars.md ; https://code.claude.com/docs/en/prompt-caching.md ; claude --help
- **Work through 'claude -p' still counts against the owner's plan limits, and hitting one can be told apart from a failure.** (verified, official, 30 Oct 2026 ; read 25 Dec 2026)
  Help article: 'when you're signed in with your Claude plan, the Claude Agent SDK and claude -p still draw from your subscription limits.' With CLAUDE_CODE_RETRY_WATCHDOG=1 the stream carries system/api_retry events with usage_limit.resets_at (Claude Code 2.1.348 or later).
  Source: https://support.claude.com/en/articles/15036540-use-the-claude-agent-sdk-with-your-claude-plan ; https://code.claude.com/docs/en/headless.md
- **After a failure, naming the kind of failure matters, and the usual repair is inserting something that was missing.** (likely, measurement, Oct 2026)
  Verify-Backtrack Loop: without the diagnosis step GPT-4o fell from 50.0 to 39.3% on AppWorld. Inserting a missing prerequisite was used in 34 to 94% of episodes, going back to a different plan far less often.
  Source: https://arxiv.org/html/2610.41564
- **A loop detector in code is cheap insurance, not a main lever for strong models.** (likely, measurement, 16 Nov 2026 ; 24 Sep 2026)
  minitap's triggers: the same page and action 3 times in the last 12, 3 actions without a change, or at most 2 pages over the last 8; a second trigger fails the subgoal. Removing it changed success by +0.6 [-5.0, +6.1]. In VLAA-GUI it was worth 4.2 points for Gemini 3 Flash at 50 steps and 0.04 for Sonnet 4.6 at 100 steps.
  Source: https://arxiv.org/html/2602.07787 ; https://arxiv.org/html/2604.21375
- **Showing a plan prevents more trouble than asking for approval along the way, and questions belong right before the risky step.** (likely, measurement, Apr 2026 ; read 25 Dec 2026)
  48 people, 192 live sessions: problematic actions happened in 58% of sessions with a plan and 85% without; people stopped only 29 of 138 (21%) that reached execution. OpenAI: finish as much as possible before asking, group imminent well-defined risky actions into one confirmation, and stop a batch before the first action that needs one.
  Source: https://arxiv.org/html/2604.04918 ; https://developers.openai.com/api/docs/guides/tools-computer-use-integration#handle-user-confirmation-and-consent
- **An agent that never asks loses jobs with missing information, and our prompt forbids asking.** (likely, measurement, 30 Dec 2025 ; Jun 2026 ; 25 Dec 2026)
  MobileWorld tasks with a missing fact: GPT-5 62.2% with 1.11 questions per task, Claude Sonnet 4.5 37.8% with 0.76. OSWorld 2.0 lists guessing instead of asking and missing information that arrives mid-task among the main failures. Our prompt says 'Never ask the owner a question. Decide sensibly.'
  Source: https://arxiv.org/html/2512.19432v3 ; https://arxiv.org/html/2606.29537 ; /Users/dogan/Desktop/Freefall/mac/src/core/prompt.rs
- **Agents on real phones hand CAPTCHA, login and payment to the person and then continue from what the page shows, not from memory.** (likely, code, 31 Jul 2026 ; 24 Dec 2026)
  Qwen-UI-Agent (over 100 physical phones): it hands control to the user for steps such as CAPTCHA, and 'After the required input or operation is completed, the task resumes from the updated environment state.' phoneshell reads any screen change it did not cause as the owner, looks every 0.8 s and waits 6 s after the last one. It also notes that iOS has one interactive display, so owner and agent cannot work at once.
  Source: https://arxiv.org/html/2607.28227 ; https://github.com/Blomega/pro-phoneshell (phoneshell/coexist.py)
- **A Live Activity can carry the progress of an hour, also while our app is suspended, if the Mac sends the updates through APNs.** (verified, official, read 25 Dec 2026)
  Apple: active for up to eight hours, then up to four more on the lock screen; at most 4 KB of data. Updates use apns-push-type liveactivity and topic <bundle id>.push-type.liveactivity. Priority 5 does not count toward the budget, 10 does; an alert lights up the device.
  Source: https://developer.apple.com/documentation/activitykit/starting-and-updating-live-activities-with-activitykit-push-notifications ; https://developer.apple.com/documentation/activitykit/displaying-live-data-with-live-activities
- **There may be a way to wake our own app from the Mac without bringing it to the front.** (unclear, sdk, 25 Dec 2026)
  devicectl device process launch has --no-activate and --background-content-fetching-enabled ('Launches the app as if for a background content fetch event'; needs the fetch background mode). Both are marked 'Not supported on all platforms', and I did not try them on the phone.
  Source: xcrun devicectl help device process launch (Xcode 27.3)
- **Gap 1 in today's code: an irreversible press whose answer is lost is not recorded, so a second press looks like the first one to the consent check.** (verified, code, working tree, 25 Dec 2026 00:42)
  In press(), enter() and open() remember(risk) runs after the act. When the phone's answer is lost, act() returns a refusal and the '?' leaves the function first. Record stays empty, unmoved was already cleared, and the consent judge is told 0 earlier times. Only the hint 'look what came of it' protects then. Read in the code, not reproduced on the phone.
  Source: /Users/dogan/Desktop/Freefall/mac/src/agent.rs (press, enter, open, act)
- **Gap 2 in today's code: an alarm, timer, reminder or appointment can be made twice, and a late answer can be taken for the next order's.** (verified, code, working tree, 25 Dec 2026)
  hand_over() waits 6 s and then tells Claude 'the phone did not answer; do it on the screen', although the app may have done it. ToApp::Order and FromApp::Did carry no id, and serve.rs gives any Did to whichever order is open. Read in the code, not reproduced.
  Source: /Users/dogan/Desktop/Freefall/mac/src/agent.rs (hand_over) ; mac/src/serve.rs (open_order) ; mac/src/companion.rs ; ios/App/Assistant.swift (carryOut)
- **The present loop cannot carry a long job: one budget for everything, nothing kept on disk, and the owner cannot steer.** (verified, code, working tree, 25 Dec 2026)
  MOST_CALLS is 25 for the whole task. After a break the owner hears 'iş yarım kalmış olabilir'. While a task runs, every message except stop, consent and order results is dropped. Record starts empty with every Agent::run. A consent question counts as no after 45 s.
  Source: /Users/dogan/Desktop/Freefall/mac/src/agent.rs ; mac/src/serve.rs ; mac/src/consent.rs
- **A test set of dependent jobs with fake orders, payments and messages looks possible on the owner's real iPhone.** (likely, measurement, 25 Dec 2026, the plan rests on it)
  I compiled all 26 iOSWorld apps (Apache-2.0, SwiftUI) unsigned for arm64 iPhoneOS with Xcode 27.3 and IPHONEOS_DEPLOYMENT_TARGET=17.0: 26 of 26 built. They seed themselves again when their data is gone. devicectl device copy from/to knows appDataContainer and appGroupDataContainer, so state could be read and reset without the screen. 15 apps use app groups and need signing for that. Installing, reading and resetting on the phone were not tried.
  Source: https://github.com/ljang0/iOSWorld (commit c59287b) ; own build ; xcrun devicectl help device copy from
- **A small test set can show large improvements only, and tasks everybody passes measure nothing.** (verified, measurement, 10 Sep 2026 ; read 25 Dec 2026 ; May 2026, the plan rests on it)
  McNemar's exact test needs at least six one-way differences for p < 0.05, whatever the size. On 58 mostly Apple-app iPhone tasks 46 were passed by all six models and no pair separated. In phoneshell's first honest run four of six failures were the benchmark's fault. Anthropic: 20 to 50 tasks from real failures are a good start, and all-of-k passes measure reliability. Meta's authors call pass@k misuse for stateful interfaces.
  Source: https://blolabel.ai/blog/leaderboard-that-cannot-rank/ ; https://www.anthropic.com/engineering/demystifying-evals-for-ai-agents ; https://arxiv.org/html/2605.08261
- **Running a job several times and picking the best run does not fit a real phone.** (likely, measurement, Oct 2025 ; May 2026 ; Oct 2025)
  Agent S3 gained 7.3 points with ten parallel runs, but in separate virtual machines. For interfaces that keep state, 'a rollout is not a candidate artifact; it is an execution that changes application state'. A plain second try helps where nothing was changed: Surfer 2 on AndroidWorld 87.1%, 90.5%, 93.1% for one, two and three tries.
  Source: https://arxiv.org/html/2510.02250 ; https://arxiv.org/html/2605.08261 ; https://arxiv.org/html/2510.19949
- **The model matters as much as the structure on very long jobs.** (likely, measurement, read 25 Dec 2026)
  OSWorld 2.0, complete tasks: Opus 4.8 20.6% at release, Opus 5 44.3% on the later leaderboard. I found no published result for Sonnet 5.6 on dependent phone jobs.
  Source: https://snorkel.ai/leaderboard/os-world-2-0/

## Options

- **Job program owned by the service: parts with needs, named values and proofs** (take): Claude's first answer decides. Short jobs stay plain action lines. Long ones begin with 'part' lines, which code checks, stores and runs one by one through the existing Agent::run. Gains: The structure with the best published result on dependent phone jobs. Independent parts go on while one waits for the owner, and only unproven parts are planned again. Risks: Over-splitting, or a wrong proof text. The strongest evidence is one paper with 19 tasks. I found no study that compares a dependency graph with an ordered list on phones. Needs: New pure module core/job.rs, a runner, new lines part, keep, need, ask, stuck.
- **Ledger for irreversible steps** (take): Key made by the service, written and synced before the press, one press, then reading back. Doubt goes to the owner, never to a second press. Gains: Nothing is done twice after a lost answer, a crash or a resume. The owner gets an exact list of what was done. Risks: Some jobs stop with a question although all went well. Receipts differ per app. Needs: core/ledger.rs, sync_all before the rename in store.rs, receipts recorded per app.
- **Proof by code, second Claude only where no text can prove it** (take): The place is opened again and the proof is read from the accessibility tree. If no text fits, the isolated judge answers and must quote; code checks that the quote is on the page. Gains: Catches false 'done' at the price of one page load, and no wrong value reaches the next part. Risks: Pages with poor labels. A judge alone catches only part of the false claims. Needs: The existing judge process with a second instruction.
- **Fresh Claude for every part with a short state block** (take): Use the spare process that is already kept warm. It gets the job, the values, what must never be repeated, what did not work, and the current page. Gains: Context and answer time stay flat for an hour. Old screens cannot mislead. Risks: Surfer 2 saw 30 to 40% fewer navigation steps with context kept across subtasks, so useful knowledge may be lost. Needs: Notes per app in the state block; a comparison on our own jobs.
- **Gates: park the part, call the owner, continue by itself** (take): Code recognises password, code, CAPTCHA, payment sheet and Face ID, lets go of the keyboard, alerts, watches until the gate is gone and starts the part again from its beginning. Gains: Login, CAPTCHA and payment no longer end a job. Other parts can run first. Risks: What the accessibility service shows of Apple Pay, Face ID and web CAPTCHAs is unknown. Agent and owner share one screen. Needs: Readings of each gate on the owner's phone.
- **iOSWorld apps on the real iPhone plus injected faults as test set** (take): Sign a subset, reset their data between runs, grade from their files, and kill the service at chosen points. Gains: Dependent jobs with fake orders, payments and messages, graded without a model and without real consequences. Risks: Up to 26 extra apps on the owner's phone. English apps on a Turkish phone. Three tasks needed corrected data (mem-034, multi-046, multi-084). Needs: The owner's yes: PLAN.md lists the apps allowed for tests and these are not on it.
- **Progress through APNs Live Activity updates sent by the Mac** (maybe): Request the activity with pushType .token and hand the token to the Mac, which sends priority 5 for progress and 10 with an alert when the owner is needed. Gains: The island stays right for an hour while our app is suspended. Risks: Needs internet on both sides and a push key. Updates can be throttled. Needs: Push Notifications capability, an APNs key in the Mac's Keychain, an HTTP/2 client.
- **App cards and habits per part** (maybe): At most ten lines per app: where things are, how a change is saved, what its receipt looks like. Loaded only for the app of the part. Habits learn parts, not whole jobs. Gains: MobileRun's best iOS result used app cards and memory. EvoSkill-GUI reports up to 16.2 points on MobileWorld from skills it revises itself. Risks: Stale or wrong cards. The effect is not isolated for iOS. Needs: J1 to J3 first; cards written only from proven parts.
- **Planning call with more effort or a stronger model** (maybe): Only the 'part' lines and new plans come from a second warm process at medium effort or with Opus; acting stays on Sonnet at low effort. Gains: Anthropic says thinking helps most for planning a sequence and recovering. In minitap's study only the deciding role needed a frontier model. Risks: A few seconds and more plan usage per long job. Needs: A comparison on the test set.
- **Separate manager, worker and reviewer calls at every step** (drop): Classic multi-agent loop such as Mobile-Agent-v3. Gains: Large gain in one study (minitap). Risks: Two to three model calls per step. Agent S2 got better and twice as fast without it. Needs: A different loop.
- **Only raise the limit of 25 turns** (drop): Change MOST_CALLS. Gains: Half of the iOSWorld failures ran out of steps. Risks: No memory, no resume, no protection against doing something twice; old screens pile up. Needs: Nothing. Useful only as the baseline of the comparison.
- **Claude Code's compaction or --resume as the job's memory** (drop): Let the CLI summarise or reload the conversation. Gains: No code. Risks: Works only from 100,000 tokens up, can lose instructions, and knows nothing about what happened on the phone. Needs: Nothing.
- **Temporal, LangGraph or DBOS** (drop): Run the job in a workflow engine. Gains: Ready-made persistence. Risks: They re-run a step from its start and leave safe repetition to us, which is the hard part. A server or a second language next to the Rust service. Needs: New runtime.
- **Best of several runs with a judge** (drop): Run the job in parallel copies and choose. Gains: 7 to 10 points on desktop virtual machines. Risks: A phone cannot be copied, and every run has real effects. A second try for parts that only read gives a similar benefit for free. Needs: Forkable devices.

## Experiments

- Can the iOSWorld apps be installed, graded and reset on the owner's iPhone? Steps: After the owner's yes: sign Notes, SkyTrip and Weather with his team, including their app groups, and install them. Write a note by hand, read the data with 'devicectl device copy from --domain-type appDataContainer' (and appGroupDataContainer), remove the data or reinstall, and launch again. Passes if: The file shows the note, the app comes back with its original data, and one reset takes under 15 s per app. If not, use Apple's own apps with 'deneme' entries as test set.
- Do parts, values and proofs beat the present loop on dependent jobs, without slowing short ones? Steps: Take 24 iOSWorld multi-app tasks without multi-046 and multi-084, translate them to Turkish, and add the 12 requests of the regression set as short ones. Run old and new alternately on the same task, always from reset data, graded from the apps' files. A timeout counts as failure, a dead tunnel as not scored. Read every failed transcript before believing it. Passes if: New wins at least six more long tasks than it loses and McNemar's exact p is below 0.05; no short task is lost; the median time of short tasks grows by less than 0.3 s. For release: every long task that counts as solved passes three times in a row.
- Is anything ever done twice or silently left out after a break? Steps: 60 runs of jobs with fake sends, orders and deletes in the iOSWorld apps. Kill the service with SIGKILL right after 'intended', right after 'pressed' and in the middle of a part, 20 times each; mix in a cut tunnel. Restart, let it finish, count effects in the apps' files. Passes if: 0 duplicates in 60 (upper limit 4.9% at 95% confidence), and every effect that is missing or uncertain is named in the report.
- What do the owner's real apps show while something is still being sent? Steps: With the owner present, in a chat with himself: airplane mode on, send one WhatsApp and one iMessage 'deneme'. Save the accessibility labels of the new bubble at once, after 60 s offline, and after the network is back. The same for a web form on a test page that answers late. Passes if: Waiting, sent and failed can be told apart by text for each app. Where they cannot, the app's card says 'cannot be confirmed' and the ledger asks the owner.
- Does code recognise each gate, and when it is over? Steps: Open and record front process and tree for: a login page, an SMS code field, a reCAPTCHA test page, an App Store purchase sheet, an Apple Pay sheet (cancelled), an app locked with Face ID, the passcode page. The owner solves each one. Then read 30 ordinary pages. Passes if: Every gate is recognised within 2 s, its end within 5 s after the owner finished, and there is no false alarm on the 30 pages. A gate that shows nothing in the tree gets a picture check.
- Which way keeps the island right for an hour while our app sleeps? Steps: One 60-minute job with 12 parts and another app in front. Compare the open socket only, APNs updates from the Mac with priority 5 and 10, and waking the app with --no-activate (with and without the background fetch option). Note when each update appears. Passes if: The right step is visible within 5 s for the whole hour, the call to the owner lights up the locked phone, and our app never comes to the front.
- Is a fresh Claude per part as good as one conversation? Steps: 12 of the long tasks, both ways, with the same parts and proofs. Record success, turns per part, tokens sent and time to the first line. Passes if: Fresh loses at most one task more and later parts are not slower. If it needs over 20% more turns, keep the conversation for two parts in the same app and start anew when the app changes.
- How often is a proof wrong? Steps: Collect 100 part ends from the runs above. Compare the verdict of code and of the judge with the truth in the apps' files. Passes if: At least 98 of 100 'proven' are true and at most 5% of finished parts are rejected. If the judge is worse than code, it may only say 'unsure', never 'proven'.

## Open questions

- May the 26 fictional iOSWorld apps, or a subset, go onto the owner's phone for tests? PLAN.md does not list them as allowed. The 12 apps SkyTrip, Weather, Notes, QuickChat, Clock, SplitPay, QuickBite, CityRide, CalTrack, MyBank, Mail and DineSpot cover only 10 of the 60 multi-app tasks completely; 24 tasks need more apps.
- What does the accessibility service show of Apple Pay, App Store purchase, Face ID and web CAPTCHAs? I found nothing published for this route.
- How well does Sonnet 5.6 do on dependent phone jobs, and is Opus worth it for the plan? I found no published numbers.
- How much of the owner's plan limit does an hour-long job use? Not documented; measure it in the first long runs.
- Is a dependency graph better than an ordered list on phones? I found no direct comparison. I recommend 'after' because independent parts can go on while one waits for the owner.
- Can BGContinuedProcessingTask be started from the Back Tap intent while the app is in the background? Apple says such a task starts in the foreground in response to someone's action, and that the system shows its own Live Activity. Unclear, so APNs is the first thing to try.
- Do presses without a finger keep the phone from locking itself during a long job or a long wait at a gate? Not checked.
- Which Artemis profile, fast or planning, produced its 99.1% on AndroidWorld? The README does not say, so its plan format is an example here, not evidence.
- The project changed while I read it (habits and teacher were being added). Code findings are from the working tree of 25 December 2026, 00:42; look functions up by name, not by line.
- Token sizes: the 500 tokens for the state block are a target, and docs/architecture.md gives 120 to 300 per page. A local read-only size measurement was stopped by this machine's bash guard and I did not retry it.
