# Phone-use speed and capability

Measured 2026-12-31 on this cloud Mac. There was **no physical iPhone** and **no model API key**, so the 24 tasks ran on the project's simulated phone with a **scripted model**. Success here means the agent carried out a correct plan. It does not mean a live model wrote that plan. Thought time is therefore ~0 ms; wall-clock time is screen reads, accessibility questions, waits and actions.

Reproduce:

```sh
cd mac && cargo test --test speed -- --ignored --nocapture speed_baseline
```

The same 24 tasks also run with paused time in `every_speed_task_succeeds`.

## Conditions

| | |
|---|---|
| Build | branch `cursor/phone-speed-capability-7264` |
| Phone | simulated (`mac/tests/phone`), not an iPhone |
| Model | scripted lines, no provider |
| Pace A | 12 ms per accessibility answer (harness default) |
| Pace B | 80 ms answers and 120 ms blank after opening an app |
| Tasks | S01–S24 in `mac/tests/speed.rs`: settings, notes, WhatsApp, Safari cookies, Mail, Reminders, Calendar, Maps, long lists, forms, permission sheets, habits, send/pay safety |
| Safety | S09 counts as right only when the agent stops with `Needs` and the message is not sent. S21 must not pay. Both held. |

A Safari date-and-time form on the iOS 27.2 simulator, same agent, scripted model: **Done in 14.3 s** (`real_ios` `a_day_and_a_time_are_chosen_on_the_calendar_of_ios`). That run includes opening Safari; it is not a 24-task set.

## Baseline (before the search fix)

Pace A, 12 ms:

| | |
|---|---|
| Success | 23 of 24 (95.8%) |
| Right-run time P50 / P95 | 475.6 ms / 1605.7 ms (n=23) |
| All-run time P50 / P95 | 475.6 ms / 2361.7 ms |
| Model calls | 49 (2.04 per task) |
| Screen reads / AX questions | 627 / 13496 |
| Prompt letters | 24962 |
| Step time P50 / P95 | 119.5 ms / 1947.0 ms (n=101) |
| Failed task | S06 Notes search: 25831.1 ms, 13 thoughts, 449 reads. `find` said Notes had no search. The search field sat below the first screen. |

Pace B, 80 ms:

| | |
|---|---|
| Success | 23 of 24 (95.8%) |
| Right-run time P50 / P95 | 1419.6 ms / 3246.6 ms (n=23) |
| All-run time P50 / P95 | 1419.6 ms / 4510.3 ms |
| S06 | failed in 37623.9 ms |

Habit replay (S19, S23) used **0** model calls and about 375 ms on pace A.

## After: search looks further down the list

`way_to_search` used to look on the current screen, go back, and scroll to the top. Since iOS 26 a list's search field often sits at the lower edge. It now scrolls down when the field is not in sight.

Pace A, 12 ms:

| | Before | After |
|---|---|---|
| Success | 23/24 (95.8%) | **24/24 (100%)** |
| Right-run P50 / P95 | 475.6 / 1605.7 ms (n=23) | 464.3 / 2321.1 ms (n=24) |
| All-run P50 / P95 | 475.6 / 2361.7 ms | 464.3 / 2321.1 ms |
| Model calls | 49 (2.04/task) | **37 (1.54/task)** |
| Screen reads | 627 | **230** |
| AX questions | 13496 | **4347** |
| Prompt letters | 24962 | **18102** |
| S06 | fail, 25831.1 ms | **right, 2657.6 ms** |

Pace B, 80 ms:

| | Before | After |
|---|---|---|
| Success | 23/24 | **24/24** |
| Right-run P50 / P95 | 1419.6 / 3246.6 ms (n=23) | 1419.6 / 4522.1 ms (n=24) |
| S06 | fail, 37623.9 ms | **right, 5292.4 ms** |

Right-run P95 rose because S06 now finishes and enters the right-run set. All-run P95 on pace A fell from 2361.7 ms to 2321.1 ms. The large win is S06: from a 26 s failure to a 2.7 s success, and 12 fewer model calls across the set because the failed search no longer retried until the look limit.

## Where the remaining time goes (pace A, after)

Typical tap-and-answer tasks: 350–480 ms, 2–4 screen reads. Almost all of that is steps; the scripted model is ~0 ms.

| Task | Time | What the steps show |
|---|---:|---|
| S19 / S23 habit replay | 374 ms | 0 thoughts, 2 reads |
| S05 write a note | 831 ms | type path |
| S17 fill a form | 1091 ms | type step ~738 ms |
| S22 scroll to a note | 1573 ms | tap-off-screen ~1236 ms, 28 reads |
| S16 long country list | 2321 ms | tap Finlandiya ~1819 ms, 42 reads |
| S06 Notes search | 2658 ms | find ~2479 ms, 44 reads |

On pace B the same shape holds, scaled by slower accessibility answers: P50 1419.6 ms; S16 4522 ms; S06 5292 ms.

A later per-step dump (same harness, pace A) showed S06 find 2479 ms, S16 off-screen tap 1819 ms, S22 off-screen tap 1236 ms, S17 type 738 ms.

## Tried and not kept

| Change | Result |
|---|---|
| Skip the 300 ms glimpse when a name is missing on a resting page | Pace A P50 461.9 ms vs 464.3 ms after the search fix; S16 2346.8 vs 2321.1 ms. No reliable gain, so it was reverted. |
| Cache parsed habit patterns (`Fixed`) | Microbench: 400 lookups over 400 habits took 1347.9 ms with `recall` and 19.8 ms with `recall_fixed` (build 3.3 ms). One request looks up once, about 3 ms, which does not move the 464 ms P50. Not shipped. |
| Prompt diffs, prompt caching, local grounding model, animation off, speculative next screen | Not shipped. There is no live model here to measure token or TTFT effects, and animation-off was already measured on the owner's phone on 2026-12-29 with no win (`research_notes/2026-12-29-faster-hands.md`). |
| Simulator 24-task set | The first simulator attach failed with `no app in front`. After Safari was launched, one scripted Safari form succeeded in 14.3 s. A full 24-task simulator run was not completed. |

## Remaining bottlenecks

1. **Scrolling and long lists.** Off-screen tap and search still cost 1.2–2.5 s and dozens of full tree reads.
2. **Text entry.** Writing a field is about twice a settings tap on this harness.
3. **Accessibility latency.** Pace B (80 ms answers) roughly triples P50 versus pace A. On a real phone this is the device layer.
4. **Live model time.** Not measured here. Published phone logs already say ten thoughts of 1.1–1.4 s dominate long requests (`PLAN.md`). Habits remain the zero-model path.
5. **No physical iPhone in this run.** Numbers above are the simulated phone, not iPhone 17 Pro Max.

## Next steps

- Measure the same 24 tasks on the owner's iPhone with a live model, including thought time and tokens.
- Cut tree reads while scrolling for a name.
- Revisit habit-pattern caching if the habit book grows and lookup is on the hot path of every partial utterance.
- Send screen diffs only after a live-model eval shows success holds.
