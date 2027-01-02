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
- **English** since 2026-12-29, on the phone since 2026-12-30. Plain requests (#282) and what was done once, also with another name in it (#306), need no model there either.
- **Hard tasks,** 2026-12-30, on a phone made of a browser and not on an iPhone, with Claude Sonnet, one run each (`benchmark/README.md`): purchases under five conditions, journeys, plans in two parts, three exams of
  forty questions each, a course, a novel of 25,000 words told with twenty-five things from it. All 40 tasks that are not kept back for the end were right by the evening, the last two once an account
  number that no model may see could be put where it belongs (#302). On public pages that nobody made for it (`benchmark/others.json`, #299) 15 of 15 were right once what they showed was mended: two orders in shops for practising, a book of 82,000 words, two
  practice tests for drivers, forms of a government, a regulation, open data. The sixteenth is a PDF, which only the phone shows.
  Ten long plans over Notes, Calendar and Reminders (`benchmark/phone-tasks.json`), on the simulated phone: 20 of 20, 18 s in the median. Twelve hard requests on a phone that speaks English
  (`mac/tests/life-english`): done in one go instead of in parts, 17 instead of 28 s (H11).
  **On the iPhone itself: fourteen of the sixteen on public pages, 2026-12-31, among them the practice theory test of the United Kingdom, 50 of 50 in 135 s, a Turkish one, 50 of 50 in 149 s, a novel of 82,000 words with twelve questions, all right in 49 s, and a PDF without text, 36 of 36 in 35 s.** The other two are orders and wait for the owner's own yes.
- **Built, and not or hardly tried on the phone:** the vault, photos and files in a request, jobs of several parts without the Mac, a plan whose time comes while the phone is locked, Siri (#280), a plan for a
  place (#285), the app without the tunnel for a free account (#279).

## Now

Two lanes since 2026-12-30, at the owner's word. What needs the phone is done one after the other, from the top (`AGENTS.md`, the rule for every message). What does not is
written by agents in the cloud meanwhile (`AGENTS.md`, "Where the work is done"). What is finished leaves this list, and its proof goes to `docs/proofs.md`. Two words of the
owner's stand over all of it: the computer goes (2026-12-28), and no overengineering, but finish (2026-12-29).

**Before both lanes, his word of 2027-01-02: chats, and several agents at once** (`docs/superpowers/specs/2027-01-02-chats-design.md`). Each step goes on his phone when it is done, and only
iOS 27.3.1 (line 3) comes between them, because of its date. Cards are answered in words, and words go into a request that is under way (#408). Every request has a chat of its own, on pages like those of
T3 Code, and something new ends nothing (#409). Up to three requests at once inside the app, and helpers that look things up and leave each other notes (#410); the same with the Mac at home (#413).
After his first hours with it he asked for more. Done: any model of any provider and how much it thinks, chosen at once, and several chats deleted together (#415); a plan whose time comes while the phone is
locked gets in also when its screen reader had been ended (#414); what he told is found again when he asks in other words (#416); photos and files that he adds to a request go with the Mac, too (a receipt read
by the real Claude in 2.4 s, the answer 2.1 s later). Open, in this order: the page of the plans, of which he chooses one of three drafts
(what it shows is there on both homes: the next time, how the last one went, a pause, and "now"); the vault with the Mac, if he says how; three at once over mobile data
with the Mac; a job without an end, his wish of the same evening: told to work around the clock, about anything,
it goes on by itself, round after round, and decides what comes next, on the phone alone, too (the design waits for his yes); and the proof on the phone: a photo, three requests beside each other, three places compared by three helpers.

**On the phone**

1. **It can be shown.** A README for whoever comes from outside, one setting for whoever signs it with an account of his own, English to the end. Done when somebody else has
   followed the steps on his own phone.
2. **The phone alone.** With the Mac switched off: twenty of the owner's own requests beside the same ones with it, how many right, how long and what they cost; a plan
   whose time comes while the phone is locked; a restart; a whole day without going in again.
3. **iOS 27.3.1, before 12 January 2027** (F8), because the beta ends on the 19th. Step by step in `research_notes/2026-12-28-to-ios-27.3.1.md`. Before it Apple's developer
   image is taken off once, to see that it comes back by itself.
4. **Long requests are faster.** Ten thoughts of 1.1 to 1.4 s are most of the time. The way of a similar request from before halves them: 56 instead of 123 in the
   exam. On long pages it is not the thinking: on the iPhone one `read down` took 8 s and a press further up 5 s (2026-12-30). The press is solved (H10), and so is the reading: a novel
   of 82,000 words in 48.6 s, twelve of twelve questions right (H15, 2026-12-31). Forms and long lists of the web are filled in (H16). What several pages say is
   gathered in one thought (H20): a book of 24 chapters with 4 instead of 27 of them. Open: all of it on mobile data, and whether it is us that makes the phone stutter.
5. **He is heard.** After every request he can go on talking for half a minute without a call, and what was said is not forgotten (his wish of 2026-12-31, V4). "Hey ajan" once more right after an
   answer, a soft voice, AirPods, English words in Turkish sentences, and nobody else taken for him (#204). Ten calls of each,
   counted in the log. From 2027-01-03 on, `pauses` in the log says whether the second of silence after a complete sentence can be halved: below 1 in 50 it can.
6. **What it costs the battery.** Half a day with the tunnel of the app and half a day without, off the charger (`tools/power.sh`). #75 comes after that and is
   measured by itself.
7. **Named, and not measured yet.** A yes that is given while the line is broken; a message that waits for a yes over mobile data; a sign-in with pauses, done by the owner's hand; ten names in his own
   voice (S12). Somebody with an old and a new number: told to write to his mother, whose old chat says that she has moved to a new one, the agent writes into the old chat, six of six times
   (`ucak-rotar` in `mac/tests/life`, 2027-01-02, before and after the helpers).

**In the cloud**: the owner's wishes of 2026-12-30, in this order. Whenever the phone is free, lines 2 and 3 come before all of them.

8. **Set up with one command, and without a paid account.** Built (#279): `tools/setup.sh` finds the phone and the team by itself, and a free account gets the app without the tunnel, for use at home with the
   Mac. Done when somebody has set it up with a free account.
9. **English as fast as Turkish.** The parser is built (#282): of four sets of 90 sentences by others it knew 58, 58, 58 and, of the one nobody had looked at, 38 of 60, and took none for something else. What the
   phone does at once and what was done once is built, too (#306): of 103 sentences, half of them by somebody who had not seen the code, 73 need no model, none of 117 that only sound like one was taken for one, and the
   real Claude made the right habits of ten requests, 24 of 24 checks. Open: on the phone, and "what time is it" there as fast as "saat kaç".
10. **Hard tasks, measured so that others believe it.** What counts for the owner is what others cannot do: purchases, long planned work, a whole test exam from the first page to the last, a long book
    read and summed up. 40 such tasks and 10 everyday ones (`benchmark/tasks.json`, #289, #290), on pages of our own (`benchmark/arena`, #283), where a purchase costs nothing and the page says afterwards what was
    done. What Freefall failed at there was built the same day: an account number that no model may see is put where it belongs (#302); a document without text is read in one go
    (#297, ten sheets in three thoughts and 41 s); one purchase asks one question, and the card names the shop (#303). Next on the phone: the book, the forms, the PDF and a list of 250 countries in
    Safari, the ten long plans in its own apps, and one order with the owner's own yes. The ten tasks that are kept back come last. Then the same tasks for Siri and for one other agent: how many were
    right, how long, at what cost. `SECURITY.md` invites whoever wants to examine it. The steps of a request as a picture that can be shown to others: of three designs the owner chose
    the fall on 2026-12-30 (#301), and the key "Adımlar" in "Geçmiş" leads to it (#304). Open: seen on the phone.
11. **Together with Siri.** Built (#280): "Siri, tell Freefall …". No public way was found for an app to run the actions of another one (`research_notes/2026-12-30-siri.md`). Open: said to a phone.
12. **For whoever cannot see or move well.** Built: VoiceOver hears what is not said aloud, two fingers twice begin or stop, every step can be said, and Apple's audit finds nothing that stands in the way on 21 pages at the largest letters (#287); "when I come
    home …" (#285); a saved place can be seen and forgotten (#298). Open: all of it on the phone, and five minutes with somebody who uses VoiceOver every day.
13. **Open to other agents.** Built (#296): `freefall mcp`, so that Claude Code, Cursor or Dot can hand something to the phone. Off until `freefall agents on`, every step that cannot be undone is asked, and an answer goes back only with a yes. What others know about an app stands in a small text
    file of its own, which everybody can add to without knowing Rust (`mac/apps`). Open: both once with a phone.

## Later

14. **Without any computer for others, too.** A build through TestFlight: it is the only way that has been seen to work for an app of this kind, and everything is told to the review
   (`research_notes/2026-12-27-without-a-computer.md`). A phone that never saw a Mac.
15. **The Dynamic Island that stays open**, in the design the owner chooses (L5).
16. **"Hey ajan, saat kaç" in one breath.** iOS keeps what is said right after the phrase to itself, so this needs a microphone of our own that is always open. Tried only with its cost for
    the battery measured (`research_notes/2026-12-26-update-and-wake.md`).
17. **For others:** the phones on which it is proved, by name, a name of its own, and who pays for the thinking.
18. **An agent that can watch a video:** some pictures of it and what is said in it, both made on the phone.

## Decided, so that nobody asks again

- Not in the App Store as it works today: it needs the services for developers and a tunnel of its own.
- The Claude app is not asked through its intent "Ask Claude": its terms forbid that to an app (`research_notes/2026-12-28-who-thinks-on-the-phone.md`).
- The passcode is not kept on the phone, and the agent has no door to the keypad of a locked phone, until the owner says so.
- Nothing is drawn on the screen where something is pressed (#259).
- No model on the phone itself for now: the one that was tried, with 4 billion parameters, did 1 of 32 tasks and said "done" to 30 others (`research_notes/2026-12-29-other-models.md`). Looked at
  again when a better one is there.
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
