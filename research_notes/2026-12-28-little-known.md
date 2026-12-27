# Skills for agents, and what hardly anybody knows about the iPhone

Looked up on 2026-12-28 in documentation, source code, papers and forums: six directions, and every find was opened again by somebody who tried to
prove it wrong. **Nothing here was tried on the phone.** Nothing was installed, and no foreign code was run. A skill file is read as text, because it
can carry orders to an agent.

## Worth trying, in this order

| what | why | the smallest test | source |
|---|---|---|---|
| A pairing that went stale after the passcode was changed | The pairing check passes and only the listener answers with nothing (reported for iOS 27.3). `mac/src/remote/failure.rs` calls a pairing unknown only when the check itself fails, so the owner would not be told to introduce the Mac anew. One empty answer is no proof: a locked phone looks the same | a unit test in `failure.rs`, no phone | [OpenMinis, coredevice-toolkit](https://github.com/OpenMinis/MinisSkills/blob/main/coredevice-toolkit/SKILL.md) |
| Performance Trace, mode Power Profiler | The phone itself records up to ten hours, for each app and extension: processor, network, display. That tells the tunnel's share, which `tools/power.sh` cannot. Open: whether the tunnel can be ticked, and whether it works on this beta | one hour with the tunnel, one without, dark screen, off the charger | [Apple](https://developer.apple.com/documentation/xcode/measuring-your-app-s-power-use-with-power-profiler.md) |
| Links into apps from their own files | Apple's CDN serves the list of pages that an app opens by a link, for Turkish shops too. With a list of search addresses, "X'te kulaklık ara" could be one line instead of open, find the field, type. Open: whether a link sent by the Mac opens the app or Safari | one line on the phone, once with `payloadURL`, once with `devicectl device process openURL` | [Apple](https://developer.apple.com/documentation/xcode/supporting-associated-domains.md), [Kagi's list, MIT](https://github.com/kagisearch/bangs) |
| "Hayır, ona değil" while the agent works | In a test of such corrections 81 of 299 lost another part of the request. Here a stopped request is forgotten (`serve/shift.rs` keeps the talk before only after an answer), so after a habit Claude does not know what "ona değil" refers to | ten pairs on the simulated phone, five from a habit | [paper](https://arxiv.org/html/2612.32416) |
| Network conditions of the developer services | Slow mobile data on the table, switched on from the Mac, gone when the connection closes. A sieve before the real try outside, for tests only | set LTE, four requests ten times, close, times back within 15 s | [pymobiledevice3 2298](https://github.com/doronz88/pymobiledevice3/issues/2298), `idevice` has `condition_inducer.rs` |

## For iOS 27.3.1 (F8)

- Others report both ways in as working on 27.3.1: over Wi-Fi from a computer ([Trail 133](https://github.com/ailtonvivaz/trail/pull/133)), and pairing and a tap
  ([Mobile Dive 41](https://github.com/PallavAg/mobile-dive/pull/41)). A start on mobile data is not confirmed there, and nobody has written about an iPhone 17 Pro Max.
- The port may be another one after the restart, and 49152 may be closed ([Henge 67](https://github.com/Leviidev/Henge/issues/67)). Read `port` and `port_source` in the log after
  three restarts before the update and one after it.
- The screen reader still hangs on 27.3, twice around the settings of a widget. Nobody has shown there that ending it helps
  ([Pinky 381](https://github.com/DIYgod/pinky/issues/381)). The forced hang of S15 belongs into the proofs after the update.
- There is no way back, so a cable and `freefall introduce` come first.

## Later, if his requests ask for it

- **A web page as a document.** Safari's inspector service gives a whole page with its fields in one question, also what lies below the screen
  ([iphone-control](https://github.com/Derrors/iphone-control)). It sees passwords, too: only fixed scripts of our own, and B5 proved again. A new connection can take 8 s.
- **"Eve varınca hatırlat."** EventKit ties a reminder to a place in one call ([Apple](https://developer.apple.com/documentation/eventkit/managing-location-based-reminders)). Users say
  that the alert on arriving often fails since iOS 26.
- **An alarm that runs our code when it is stopped** ([Apple](https://developer.apple.com/documentation/alarmkit/alarmmanager/alarmconfiguration)): the day's weather and calendar without a Mac. Reports
  disagree on a locked phone.
- **Messages of other apps by the notification trigger** of iOS 27 ([WWDC26 310](https://developer.apple.com/videos/play/wwdc2026/310/)): "kim yazdı" without opening an app. Stores the words of others,
  and waits for his word on Kestirmeler (N3).
- **WhatsApp's own action "Send Message" in Kestirmeler** is said to send without opening the app. Only blogs say so, and a sent message cannot be undone.
- **The screen stays on during a job:** a button of the touch service without a meaning, every 12 s, is said to reset the timer
  ([agent-iphone](https://github.com/minpeter/agent-iphone/blob/main/docs/guides/lifecycle-and-keep-awake.md), AGPL: the fact, not the code). One project's report.
- **The phone films its own screen** at 60 pictures a second (`devicectl device capture screenrecording`, Xcode 27.3): proofs of the island and of short flashes.
- **A way in on mobile data by a shortcut** that waits for the app's word instead of a fixed time ([Mobile Dive 34](https://github.com/PallavAg/mobile-dive/pull/34)).
- **Which web domains an app names**, asked of the phone itself (`Entitlements` in the lookup of installed apps). No source says whether iOS answers it.
- **Our TCP answers nothing for a connection that is gone** ([jktcp 5](https://github.com/jkcoxson/jktcp/pull/5)). Harm to the service is not shown.
- **An exam that is too kind:** `fits` in `mac/tests/hard.rs` looks for a piece of text, so "16:40" passes for "6:40" (read, not run).
- **A value that a later message has changed**, such as a new number or time: agents miss it most of the time ([paper](https://arxiv.org/html/2611.41383)). A later message may only lead to a question.

## Skills for the agents who build

- **Apple's own, inside Xcode 27.3:** App Intents, SwiftUI, Siri, foundation models, localization, and a style guide for Turkish. `xcrun agent skills export --output-dir <folder>`. The best source for
  our intents and for line 9. They forbid interfaces that are not public, which is right for App Intents and wrong for the way into the phone. Apple's text: never into this repository.
- **ipsw** ([MIT](https://github.com/blacktop/ipsw/blob/master/skills/ipsw/SKILL.md)): comparing two builds of iOS. Useful before F8, but it needs a tool and 10 to 15 GB for each image.
- Trail of Bits' `rust-review` and a Swift concurrency skill are sound and bring little that is not known.

## Looked at and left

Apple's forwarding of notifications to accessories, the door to Siri's intents for a paired computer, the sound stream of the display service, being the default app for calls, app maps of other
projects, lists of URL schemes: true, but of no use to him, or closed to us.

## What nobody answered

A wake word in Turkish and what it costs the battery; better recognition of Turkish names; a free Turkish voice that is better than ours; a test set against orders hidden in pages and messages.
