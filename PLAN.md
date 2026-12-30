# Plan

Freefall operates its owner's iPhone: say it, and it is done. This file says where it stands, what is done next, and how work here is done. It is loaded
into every session through `CLAUDE.md`, so it stays short.

What was proved, part by part, is in [docs/proofs.md](docs/proofs.md); a letter with a number, such as F8, means a part there. The plan as it grew until
2026-12-30, with every detail, is in the history: `git show bed85531:PLAN.md`.

## Where it stands

2026-12-30, on one iPhone 17 Pro Max with iOS 27.2 beta 4.

- **In use every day, in Turkish.** Requests through one app or several, at home and on mobile data. Alarms, reminders, appointments, settings and whatever was
  done before need no model. Questions for the internet, plans for later, and a question before anything that cannot be undone.
- **With a Mac or without one.** The agent runs in the service on the Mac or inside the app. Without the Mac the phone pairs with itself, and whoever thinks is asked
  with an API key of the owner's.
- **English** since 2026-12-29, on the phone since 2026-12-30. Every request is thought about, and nothing is learned from it yet.
- **Built, and hardly tried on the phone:** the vault, photos and files in a request, jobs of several parts without the Mac, a plan whose time comes while the phone is locked.

## Now

One after the other, from the top (`AGENTS.md`, the rule for every message). What is finished leaves this list, and its proof goes to `docs/proofs.md`. Two words of
the owner's stand over all of it: the computer goes (2026-12-28), and no overengineering, but finish (2026-12-29).

1. **It can be shown.** A README for whoever comes from outside, one setting for whoever signs it with an account of his own, English to the end. Done when somebody else has
   followed the steps on his own phone.
2. **The phone alone.** With the Mac switched off: twenty of the owner's own requests beside the same ones with it, how many right, how long and what they cost; a plan
   whose time comes while the phone is locked; a restart; a whole day without going in again.
3. **iOS 27.3.1, before 12 January 2027** (F8), because the beta ends on the 19th. Step by step in `research_notes/2026-12-28-to-ios-27.3.1.md`. Before it Apple's developer
   image is taken off once, to see that it comes back by itself.
4. **Long requests are faster.** Ten thoughts of 1.1 to 1.4 s are most of the time. The way of a similar request from before halves them: 56 instead of 123 in the
   exam. Open: the same on the phone, at home and on mobile data, and whether it is us that makes the phone stutter.
5. **He is heard.** "Hey ajan" once more right after an answer, a soft voice, AirPods, English words in Turkish sentences, and nobody else taken for him (#204). Ten calls of each,
   counted in the log. From 2027-01-03 on, `pauses` in the log says whether the second of silence after a complete sentence can be halved: below 1 in 50 it can.
6. **What it costs the battery.** Half a day with the tunnel of the app and half a day without, off the charger (`tools/power.sh`). #75 comes after that and is
   measured by itself.
7. **Named, and not measured yet.** A yes that is given while the line is broken; a message that waits for a yes over mobile data; a sign-in with pauses, done by the owner's hand; ten names in his own
   voice (S12).

## Later

8. **Without any computer for others, too.** A build through TestFlight: it is the only way that has been seen to work for an app of this kind, and everything is told to the review
   (`research_notes/2026-12-27-without-a-computer.md`). A phone that never saw a Mac.
9. **English without a model** for the most common requests, as `ios/Reflex` does it in Turkish.
10. **The Dynamic Island that stays open**, in the design the owner chooses (L5).
11. **"Hey ajan, saat kaç" in one breath.** iOS keeps what is said right after the phrase to itself, so this needs a microphone of our own that is always open. Tried only with its cost for
    the battery measured (`research_notes/2026-12-26-update-and-wake.md`).
12. **For others:** a setup without help, the phones on which it is proved, by name, a look from outside at its safety, a name of its own, and who pays for the thinking.
13. **An agent that can watch a video:** some pictures of it and what is said in it, both made on the phone.

## Decided, so that nobody asks again

- Not in the App Store as it works today: it needs the services for developers and a tunnel of its own.
- The Claude app is not asked through its intent "Ask Claude": its terms forbid that to an app (`research_notes/2026-12-28-who-thinks-on-the-phone.md`).
- The passcode is not kept on the phone, and the agent has no door to the keypad of a locked phone, until the owner says so.
- Nothing is drawn on the screen where something is pressed (#259).
- Asking a model for several presses at once was measured three times and dropped: as many thoughts, twice as many refused lines.

## How to work with this file

1. Read it before every task, and take the next open task whose needs are all done.
2. Do not trust what you think you know. Before building, look it up: Apple's documentation and the SDK interfaces first,
   then source code on GitHub, developer sites, Reddit and X. Findings and their sources go into `research_notes/`.
3. Build it, then run its proof on the owner's phone, not in a simulator and not in the head.
4. Mark a part `[x]` in `docs/proofs.md` only after its proof passed, and write the result and the date next to it. What the other marks mean is said there.
5. After every task run the regression set at the end. A task that breaks another one is not done.
6. Two measures decide everything: time from the last word to the effect, and whether it was the right thing.

## Regression set

- `cd mac && cargo test`, `cargo clippy --all-targets`; `cd mac/vendor/jktcp && cargo test`; `cd ios/Reflex && swift test`;
  `cd ios/Looks && swift test`.
- `tools/check.sh "App Store'da Netflix sayfasını aç|Netflix|0" "Safari'de Ayasofya'yı ara|Ayasofya|0" "Ayarlar'da pil sayfasını
  aç|Pil|0" "Hesap Makinesi'ni aç|Hesap Makinesi|0"` once these are learned.
- `cd mac && cargo test --features live-eval --test consent -- --ignored --nocapture` after any change to consent, prompts of the judge or modes.
- `cd mac && cargo test --features live-eval --test memory -- --ignored --nocapture` after any change to the memory, its prompt or the agent's.
- `cd mac && cargo test --features live-eval --test hard -- --ignored --nocapture` after any change to the prompt, to how a page is read or to
  what a refused step says. The ten that are kept back (`HELD=1`) are asked only at the end.
- `cd mac && cargo test --features live-eval --test planner -- --ignored --nocapture` after any change to the prompt or an ability, and the same with `--test jobs`
  after any change to jobs.
- `tools/tour.sh "App Store'da Spotify sayfasını aç" "Yazı tipi boyutu ayarını aç" "saat kaç" "ayın 29'unda saat 2'de deneme
  toplantım var takvime kaydet" "geri al"`. Times must not grow.
- Test entries carry the word "deneme" and are taken back. Apps allowed for tests: Clock, Weather, Calculator, Maps, Calendar,
  Reminders, Notes, Safari, App Store, WhatsApp, Messages, Settings, Freefall. No message is sent without the owner.
