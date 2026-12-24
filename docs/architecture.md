# Freefall: architecture

Freefall is a personal agent that operates the owner's iPhone by itself: the owner says what they want, the phone
does it and answers. It has no running cost beyond a Claude plan the owner already pays for, and it is built for speed.

It is for the owner's own phone, signed with the owner's own certificate. It is not an App Store app.

## Decisions

| Question | Decision | Evidence |
|---|---|---|
| Cloud agent or small local agent? | **The agent lives on the phone, its brain is Claude in the cloud.** Loop, eyes, hands, memory and safety gate run on the phone. Only the choice of the next step is asked outside. | 40 single decisions on real iOS 27 screens, Turkish tasks (`lab/model-bench`): Claude Sonnet 5.6 40/40 in 0.69 s, Haiku 5.5 40/40 in 0.59 s, local Qwen3.5 4B 31/40, local Gemma 4 E2B 30/40. |
| Which Claude? | **Sonnet 5.6, low effort.** | Ten checked multi-step tasks: Sonnet 10/10, Haiku 9/10, at the same speed. Haiku reported a wrong calendar entry as done. |
| Which access to Claude? | **The owner's own Claude Code sign-in on their Mac**, one warm headless process per task, without tools. | Supported for own use and counted against the normal plan limits. Putting the plan's token on the phone is not allowed. |
| What controls the phone? | **An XCUITest runner on the phone** that calls testmanagerd directly. | Reads the full tree and needs no VPN, so Tailscale stays free for the way to the Mac. Runs on the owner's iPhone 17 Pro Max without Xcode. |
| How does it see? | **Text, not pictures**: the accessibility tree cut down to a numbered list. | A page of 130 to 290 elements becomes 10 to 30 lines, about 120 to 300 tokens. |
| How does it get faster over time? | **Learned tasks replay without a model.** Every control is found again by name, and a run has to succeed the same way twice before it is trusted. | Simulator: 9.7 s with the model, 1.2 to 3.6 s from memory for the same three steps. |
| Fully autonomous, but safe? | **A gate in code**: controls that pay, send or delete work only when the owner's own words asked for that, once per task. | Screen text misleads models (23 to 67 % in published mobile tests), so the gate does not ask one. |

## One step

```mermaid
sequenceDiagram
    participant O as Owner
    participant A as Freefall app
    participant R as Runner (on the phone)
    participant B as Brain (owner's Mac)
    participant C as Claude
    O->>A: speaks (Action button)
    A->>R: task as text, signed with a shared secret (127.0.0.1)
    R->>R: trusted skill? replay from memory
    loop until done
        R->>R: read screen (tree to numbered list)
        R->>B: result of last step + screen (WebSocket over Tailscale)
        B->>C: same warm session, cached prefix
        C-->>B: tap 4
        B-->>R: line, as soon as it is complete
        R->>R: find the item again, gate, touch, wait until settled
    end
    R->>A: answer
    A->>O: speaks or notifies
```

The app (left side) is not built yet; tasks reach the runner through a configuration file or from the Mac.

Measured medians:

| Part | iPhone 17 Pro Max, iOS 27.2, Tailscale | Simulator on an M4 Mac |
|---|---|---|
| Read a page | 88 ms (292 elements) | 35 ms (177 elements) |
| Claude's decision, network included | 0.8 s | 0.8 s |
| Touch, with finding the item again | 0.33 s | 0.31 s |
| New page settled and read | 0.75 s | 0.3 to 0.4 s |
| **One step** | **about 1.9 s** | about 1.5 s |

Whole tasks on the iPhone, inside Settings: 1.2 to 7.3 s. In the simulator: @@SIM@@.

## Parts

- **`prototype/core`** (Swift package, no device code): screen encoding, action grammar, safety gate, skills. Pure
  functions, tested on the Mac.
- **`prototype/phone`**: the runner. `PhoneIO` is the only file that touches private API. `Phone` reads and acts,
  `Brain` is the connection, `SkillStore` the memory, `Agent` the loop. `Agent.touch` is the only place where a control
  is pressed, for the model and for replays alike.
- **`prototype/brain`** (Python): WebSocket server on the Mac. Keeps one started `claude` process per model ready, gives
  each task its own session, streams finished action lines.
- **`prototype/tools`**: `run_tasks.py` runs tasks on a simulator or a phone, `evaluate.py` checks ten tasks against the
  simulator's own databases.
- **`lab`**: the experiments behind the numbers. `control-bench` measures the phone side, `model-bench` the decisions.

## Safety

- The gate knows control names in Turkish and English, splits developer names such as `sendButton`, reads the whole
  sheet behind a plain "OK", and judges the keyboard's Return key by what it says.
- Only request forms of a verb count. "Read the message he sent" and "do not send it" allow nothing.
- Nothing irreversible is ever learned or replayed.
- The Claude process has no tools, no MCP servers and no attachments, so text on a screen cannot reach files on the Mac.
- `look-only` sessions cannot type, change values or flip switches, and `onlyApps` limits a session to named apps.
- What leaves the phone: the visible text of every page the agent works on goes through the owner's Mac to Anthropic.

Open holes: the gate knows words, not meaning, so an unlabeled icon that sends passes. Data read in one app can be typed
into a web address. Both need a rule before the agent runs without anybody near it.

## Rules learned from the experiments

1. Ask the daemon which app is in front. XCUIApplication keeps the old process of an app that was started again.
2. Look an item up again right before touching it. Pages insert rows while the model thinks.
3. Item numbers belong to the screen the model saw. Lines after a page change are dropped.
4. An app that is starting is in front before it answers and before it shows anything.
5. A system alert belongs to SpringBoard and hides every app. It is just another screen to the model.
6. Never end an app to reset it. Ending is not finished when it is reported, and the owner loses their place.
7. Ask for 9 attributes, not XCTest's 22: 88 instead of 137 ms per page on the phone.
8. Do not wait for "animations ended". It blocks for a minute on pages that never stop moving.
9. Read typed text back. Keys can get lost or be autocorrected.

## Rejected

- **Local model as the brain.** 75 to 78 % per decision is about one in ten for an eight-step task. An iPhone also blocks
  the GPU for apps that are not in front, and Apple's own model refuses after a handful of background calls on battery.
- **Free cloud tiers.** 100 to 500 requests a day, and Google's terms do not cover private use in the EU.
- **App Intents of other apps.** iOS ships hundreds, but refuses them to a test runner (tested: "Your app does not have
  permission to perform this").
- **CoreDevice control over a loopback VPN** (Mobile Dive, Pinky). Faster touches (23 to 61 ms), but iOS allows one VPN at
  a time, which rules out Tailscale to the Mac, and new connections are refused on cellular. Plan B if the runner fails.
- **Live video like Skydive.** Needs OpenAI's model; its $100 plan covers about five hours a week.
- **Forking an existing agent.** Stardive and iCTRL (Apache-2.0) are good references for edge cases, but bring paid
  providers, HTTP between two apps and an encryption layer that a single process does not need.

## Not proven yet

Most dangerous first:

1. The runner was started like an app, without Xcode, by a command from the Mac. A tap on its icon, and a start after a
   restart of the phone, still have to be tried by hand.
2. It ran for one minute in the background. Hours, screen sleep and memory pressure are unknown.
3. The apps the owner really uses have to expose a readable tree. If one does not, it needs a screenshot step.
4. Step time over cellular.
5. Speech in Turkish through the Action button. Apple's `DictationTranscriber` lists Turkish and runs on the phone.

Known limits: a locked phone cannot be operated, the Mac has to be awake for tasks that are not learned, the agent uses
the screen while it works, and iOS shows an automation notice.
