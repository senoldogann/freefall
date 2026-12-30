# Task: "when I come home …"

Branch: `claude/when-i-come-home`

## Why

"Every morning at eight tell me the weather" works: a plan (`mac/src/core/schedule.rs`, `When`). The owner wants the same for a place: "eve varınca ışıkları aç", "işten çıkınca eşime yola çıktım yaz", "when I get home remind me to feed the cat".

## Part 1: what iOS 27.2 allows. Look it up first, and write it down

`research_notes/2026-12-30-places.md`, one page, each answer with Apple's sentence, its address and date; a guess is called a guess.

1. `CLMonitor` with a circular condition, region monitoring, visits, and `UNLocationNotificationTrigger`: which of them wakes an app that is not running, on a locked phone, after a restart; which permission each needs ("while using" or "always"); how small the circle may be, how late it comes, what it costs the battery, how many there may be.
2. What the app may do in the time it gets then (seconds, Live Activity, microphone, network).
3. The Shortcuts app has an automation for arriving that can run an intent without asking. What of that can an app set up by itself, what not.

## Part 2: the smallest thing that works

- `When` gets a third kind beside "once" and "weekly": arriving at or leaving a place that has a name ("home", "work"). The model writes it in the same line as the others (`schedule "arrive home" "…"`, `schedule "leave work" "…"`); its instructions, the list of plans, deleting a plan and what the owner is told about it follow (`core/prompt.rs`, `core/narrate.rs`, every place that
  matches on `When`; both languages, `say!`). Files of plans stay readable for the version before, and an older app or an older Mac must not lose or misread a plan it does not know.
- Where "home" is, the phone knows and nobody else: the place never leaves the phone, neither to the Mac nor to a model. Only its name does. The owner tells it once, where he stands ("burası evim", "this is my home"), or the app asks when the first such plan is made and he is there. No map, no search, no page for it.
- The app watches the places that plans need, and only as long as there is such a plan. When it happens, it does what happens when the time of a plan has come: read how a plan begins today with a Mac (`mac/src/serve/asleep.rs`, `serve/work.rs`) and without one (`ios/App/PlanAlerts.swift`, `KeptPlans.swift`, `Assistant.startPlan`), and take the same way. A plan that comes due is announced or carried out as it is there, with
  the same questions before what cannot be undone.
- It is asked for the permission it needs when the first such plan is made, in one plain sentence, and never before. If the answer is no, the plan is not made, and he hears why.
- It never happens twice for one arrival (a phone that wavers at the edge of the circle), and not at once when the plan is made while he is there already.

## Proof

- In `mac/` and `engine/`: reading and writing the new kind, old files, the lines of the model, the list, deleting. All tests, clippy.
- In the app: what decides (has he arrived, is it the same arrival, is he there already, does anybody still need this place) as functions with tests in `ios/Tests`; GitHub's check `app` runs them.
- Say plainly what only a phone and a walk can show.
