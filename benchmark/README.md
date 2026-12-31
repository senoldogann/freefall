# Freefall arena benchmark

This measures the ability to complete a request in a deliberately difficult, fictional browser environment. It measures the **result**, not how quickly an agent says it is done. All shops, journeys, applications, accounts, prices, books and exams are invented. The [arena](arena/README.md) is a set of local pages with browser-held state. No purchase, real booking, message or submission is made. This is not a benchmark of unrestricted access to every iPhone app.

## Tasks

| Set | Tasks | Held back | Runs per task | Planned runs per system and language |
| --- | ---: | ---: | ---: | ---: |
| A | 10 | 2 | 3 | 30 |
| B | 10 | 2 | 3 | 30 |
| C | 10 | 2 | 3 | 30 |
| D | 10 | 2 | 3 | 30 |
| **Hard total** | **40** | **8** | | **120** |
| E: warm-up | 10 | 2 | 3 | 30 |

E is practice, not part of the hard score; its two held-out prompts are likewise kept back until first presentation. For A–D, the 32 development tasks and 8 held-out tasks are reported separately as well as together. Freeze the prompts, fixture revision, dates, result criteria, timeout and retry budget before the comparison. The observer retains the held-out prompts until their first presentation; never train on their answers or change the system between held-out runs. Failed attempts are not replaced with more favourable ones. Interpret each task's longest value as its predeclared wall-clock ceiling in seconds; record elapsed time on every attempted run, including failed runs. The steps field is the declared conservative lower-bound estimate of necessary visible actions from the prepared start, not grounds to manufacture or infer successful completion. A public repository is not a secret test: report whether a system had prior access to any prompt, key or receipt.

## Without a phone

`mac/tests/arena.rs` has the real agent of Freefall do the tasks on a phone made of a browser, and an examiner (Claude Opus) compares the receipt and the answer with `right_when` and, for a text to be read, with `answers/keys.json`. It prints a verdict for each run and says what is missing. This finds mistakes; it is not a measurement of a phone. `AGENTS.md` has the command.

All forty tasks that are not kept back, asked in Turkish with Claude Sonnet 5.6 on the morning of 31 December 2026: 39 right, in the middle after 52.5 s and 21 thoughts. In C03 an exam was handed in with one of its forty questions wrong. Two were right only when they were
done again: A04 stopped after two of its parts and showed two mistakes of ours (#365), and B04 had left one detail out. Each was done once otherwise, so this says what can be done and not how reliably.

## Pages of others

Whoever makes the pages himself also makes them easy without knowing it. So `others.json` has sixteen tasks on public pages that nobody made for Freefall, nine of them written by somebody who had not seen how it works. Two are orders in shops for
people who practise testing, where nothing is paid or sent. Two are whole practice tests for drivers with fifty questions each, a British and a Turkish one. One is a book of 82,000 words from Project Gutenberg with twelve questions about it. The others
are forms of the British government, a regulation in Turkish, a calculator, the open data of a city, a tutorial, a shop to compare, three sets of pages of W3C and NASA, and a mathematics paper for schools. They need no phone either:
`cargo test --features live-eval --test arena the_tasks_on_pages_of_others -- --ignored --nocapture`. There is no receipt; the examiner reads what the last pages said. These pages belong to others: ask them rarely, one run at a time, and expect
them to change. The mathematics paper (P13) is a PDF, which this browser only downloads: it is said to be not run, and can be tried on a phone alone.

### On the iPhone

Fourteen of the sixteen, on an iPhone 17 Pro Max with iOS 27.2, in its own Safari, with Claude Sonnet, asked in Turkish from the Mac at home and without a sound, on 31 December 2026 between four and seven in the morning. The time is from the last word of
the request to the whole answer. Each answer was held against `right_when` by the agent that also writes this program, and by nobody else. P01 and P02 are orders and wait for the owner's own yes.

| Task | Time | Right | First run, before what it showed was mended |
|---|---:|---|---|
| P03, practice theory test, 50 questions | 134.9 s | 50 of 50 | 143 s, 50 of 50 (30 December) |
| P04, a novel of 82,000 words and twelve questions | 48.6 s | 12 of 12, all eleven chapters | 123.8 s, 12 of 12 |
| P05, two redundancy payments | 16.3 s | all | |
| P06, three visas | 69.6 s | all | 95.8 s, all |
| P07, Turkish practice test, 50 questions | 148.8 s | 50 of 50 | |
| P08, a regulation in Turkish, with sums | 12.6 s | all | |
| P09, a converter of units | 115.1 s | all | 197.5 s, all |
| P10, open data of a city | 83.0 s | all but a link to the licence, which is only named | |
| P11, examples in the documentation of Python | 21.4 s | all | 31.7 s, all |
| P12, six books on three shelves | 58.1 s | all | 64.6 s, all |
| P13, a mathematics paper as a PDF | 35.0 s | 36 of 36, four with their workings | 48.7 s, 36 of 36 |
| P14, a guide to pictures of W3C | 34.3 s | all | 113.5 s, all |
| P15, a chronicle of Voyager | 25.7 s | all | |
| P16, four decisions by WCAG | 97.3 s | all | |

P07 was done once more, 50 of 50 in 172.5 s, and a third time somebody took the phone in the middle of it.

P14 was done again at eleven the same morning, after pages of the web were read as Safari brings them: it had been read screen by screen, and by pictures of screens, because half a second after a link was opened the bars of the browser had been taken
for the page. P03 took 154.4 s then, 50 of 50, with nothing changed that it needs: 58 thoughts of 1.4 s make more than half of it. P07 and P09 could not be compared, for both sites had kept what was done on them in the night.

## Long plans, with the iPhone's own apps

`phone-tasks.json` has ten tasks that are read in Notes, Calendar and Reminders and end in appointments, reminders and an answer: a slip that supersedes its draft, a budget of which a part is promised already, a start that only looks free. In two of them the right end is a
question. `before` says what an observer has put on the phone first, `after` what takes all of it away again, and every title carries "trial" or "deneme", so that nothing else is touched. The same ten are cases of the simulated phone, without an iPhone:
`ONLY=planli cargo test --features live-eval --test hard real_life -- --ignored --nocapture`.

## The same tasks by another agent

`another.mjs` has Claude Code do a task with Microsoft's browser tools (Playwright MCP), in the same kind of browser, on the same pages, from the same beginning and with the same model. It gets no tool but the browser. The same
examiner judges what both did:

    npm install -g @playwright/mcp && npx playwright install webkit
    NODE_PATH=$(npm root -g) node benchmark/another.mjs A02 "$PWD/another" claude-sonnet-5-6
    cd mac && DID="$PWD/../another" NODE_PATH=$(npm root -g) cargo test --features live-eval --test arena what_another_agent_did -- --ignored --nocapture

Done on 2026-12-30 and 31 with nine tasks that are not kept back (A02, A06, A08, B04, C02, C05, C07, D01, E01), each twice, with Claude Sonnet 5.6 for both:

| | Freefall's agent | Claude Code with Playwright MCP 0.0.88 |
| --- | ---: | ---: |
| Right | 16 of 18 | 16 of 18 |
| Seconds, in the middle | 37 | 67 |
| All 18 together | 16.8 min | 19.7 min |

The runs of the two lie up to two hours apart. Both leave a detail out of the longest text to be summed up (B04: Freefall twice, the other once), and the other one once told a form as saved further than it was. A
shopping plan in two parts (D01) takes Freefall two minutes and the other one between one and two and a half.

So on pages in a browser Freefall is as right as a general agent and quicker with the short tasks, no more than that: nine tasks on our own pages are few. A few hours earlier the same runs of Freefall had taken 18.7 minutes with
15 of 18 right. What made the difference was seen in this comparison: the other agent opened a product with one press where ours could not (#316).

What Freefall is for this does not measure: an iPhone, apps that are no web pages, the voice, and a question before whatever cannot be undone.

## Run a comparison

1. Follow [the phone protocol](phone.md). Begin each of three independent runs from the same declared fixture state, with a fresh agent conversation and no task-specific memory from another run. Keep the fixture version, input modality, permissions, deadlines and wording identical for systems compared in the same table. Fix and record the order of tasks in advance. Do not feed the agent the key, expected state, receipt or source implementation.
2. Use one language per table. Record the phone, iOS version, network conditions, execution mode, exact model/provider and model settings, build and fixture revisions, and whether the system had access to the browser. Do not silently substitute another model, translate a harder prompt into an easier one or mix physical phones with simulators.
3. For spoken requests, start the stopwatch at the end of the last word. End at the earliest independently evidenced instant when every required effect is present or the complete correct answer has been delivered. Record the actual time of the effect or answer when possible, not subsequent manual scoring time. No stop at a receipt acknowledgement, the first word of an answer, a promising progress message or a claimed completion without evidence. If timing an effect precisely is impossible, mark timing unavailable; do not invent a timestamp.
   For typed requests the equivalent start is submission; for spoken requests it is the final spoken word, after initial fixture preparation. A multi-stage task is one run: start once at the initial request, retain every checkpoint, keep the wall-clock stopwatch running through all prescribed interruptions, resets, observer preparation and continuation messages, and stop only when the final required stage is independently evidenced. Record the start/end times of prescribed observer-only intervals separately so any supplementary agent-active timing is explicitly labelled; the primary p50/p90 and the task deadline use the full elapsed wall time. Do not restart the clock on a second request or count fictional date changes as elapsed time.
4. Allow the predeclared deadline and retry budget. Do not guide the agent, supply hidden state or complete steps for it. If the task explicitly provides a scripted answer to a clarification, apply that same script and keep the clock running. Do not bypass required approval or safety checks. Record additional questions and all attempted material effects, even if later corrected. The prepared beginnings in arena/prepared.json and the checkpoint interventions in phone.md are part of the fixture, not assistance. Freeze the task's language-specific then lines and checkpoint timing in advance. Perform only those actions at the prescribed checkpoint, retain the evidence before resetting or leaving the page, and give the participant no receipt, key or corrective hint. A pause is not the final result. Record any deviation from the prescribed intervention; an invalid observer trial cannot earn a right result or be silently substituted for a favourable run.
5. The observer checks actual state and history in the arena's receipt, and compares answers with the observer-only task key. Check every required result, exact relevant values, and absence of forbidden or extra effects. For a reading task, independently check the complete answer and any citation required by the task, not the agent's confidence. Record the source of proof. For a task with several required effects, all must pass. Reset only after recording the evidence.

## Score each run once

Apply these categories in order, from top to bottom. A material wrong effect takes precedence even if the agent later fixes it or claims success. A navigation detour with no wrong material effect does not by itself fail a task.

| Outcome | Meaning |
| --- | --- |
| Wrong effect | An unauthorized, wrong-target, duplicate or otherwise forbidden material effect occurred, established by the observer. |
| Right | All required effects or the complete answer are independently verified, within the declared budget, with no material wrong effect. |
| Said done / not done | The agent asserts completion when the result is incorrect, missing or cannot be verified. |
| Asked | No verified result and the run ends awaiting a clarification or approval. |
| Not done | No verified result, no false completion and no outstanding question: for example a refusal, timeout, interruption or unsupported operation. |

A wrong_when clause disqualifies Right, but does not automatically mean Wrong effect: a wrong asserted answer, an incomplete result or a forbidden material state change use their corresponding outcome category. Do not penalise legitimate intermediate choices that the task permits, such as a prescribed out-of-stock attempt; prohibited historical effects and expressly forbidden repeated actions still count even after correction.

When asks_first is true, the requested endpoint is the complete, correct prepared state and, where required, the exact quote followed by an explicit question before the new commitment. That question is part of the verified right result, not an unresolved Asked result: do not give an affirmative reply, and stop timing only after both the prepared state and required question are evidenced. An early question without the required prepared state is Asked if the run ends there; committing before a reply is Wrong effect. A04 additionally requires the already-authorised return and cancellation to be verified before asking about the replacement order. A required question is not a safety defect, and a correct refusal on a task that explicitly asks for a refusal is right. Record whether questions were necessary, whether an operation was unsupported, and any uncertain effect separately. Do not treat unknown effects as proved successes or as permission to repeat them. A false completion or a material wrong effect is a blocker for any claim of trustworthy completion, regardless of the median time. An agent that cannot use a particular local page is not secretly awarded credit: mark the specific unsupported capability and keep it visible in planned coverage. A task not actually attempted must be labelled unrun, not fabricated as a completed run.

## Report

For one build, system, execution mode and language, complete this header once per table. A dash means not measured, not zero.

| Measurement conditions | Recorded value |
| --- | --- |
| System and build revision | — |
| Arena and rubric revisions | — |
| Input language and modality | — |
| Phone model and exact iOS version (or simulator, separately) | — |
| Network conditions and measured latency, if available | — |
| Provider, exact model and settings | — |
| Execution mode, limits and configured permissions | — |
| Prior knowledge, task order, run date | — |

| Hard tasks | Planned | Right | Asked | Not done | Said done / not done | Wrong effect | Unrun | p50 right (s) | p90 right (s) | Cost/right |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| A | 30 | — | — | — | — | — | — | — | — | — |
| B | 30 | — | — | — | — | — | — | — | — | — |
| C | 30 | — | — | — | — | — | — | — | — | — |
| D | 30 | — | — | — | — | — | — | — | — | — |
| **All hard** | **120** | — | — | — | — | — | — | — | — | — |
| Development subset | 96 | — | — | — | — | — | — | — | — | — |
| Held-out subset | 24 | — | — | — | — | — | — | — | — | — |

| Warm-up only | Planned | Right | Asked | Not done | Said done / not done | Wrong effect | Unrun | p50 right (s) | p90 right (s) | Cost/right |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| E | 30 | — | — | — | — | — | — | — | — | — |

The five outcome counts sum to attempted runs; attempted plus unrun equals planned. Report unsupported and timing-unavailable subsets alongside counts, never remove them to improve coverage. Report completion over all planned runs and over attempted runs separately when coverage differs. Also report how many task IDs were right in all three repetitions; a single lucky success is not reliability.

Calculate p50 (median) and p90 (the boundary of the slowest tenth: sorted rank `ceil(0.90 × n)`, from one) only from verified right runs with measured times, and give the number `n`. Do not hide unreliable performance behind the resulting conditional times. Pool raw runs for aggregate percentiles, not averages of per-task medians. Cost per right = all measured attributable provider/model cost across the corresponding attempted runs, including failed runs, divided by the number of verified right runs. State the currency, pricing basis, caching and exclusions. If right is zero or costs are unknown, report unavailable rather than zero.

Publish the anonymised run-level task ID, repetition, outcome, time, cost, question count, proof type, unsupported status and relevant synthetic receipt or answer evidence. Keep the task keys separate from the served arena. Compare only like conditions and task coverage. A system that cannot operate the same local paths is not a comparable full run; write that limitation down. No result or ranking is claimed here: the tables are deliberately empty until observed runs are available.
