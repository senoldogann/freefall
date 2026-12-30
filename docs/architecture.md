# Freefall: how it works

Freefall operates its owner's iPhone: he says what he wants, the phone does it and answers. It is his own program on his own
phone, signed with his own certificate, not an App Store app. It needs a phone
that was prepared for it. Beyond the Claude plan he has already it costs nothing, unless he chooses a provider that he pays by use.

What is planned and what was proved stands in `PLAN.md`; the sources behind the decisions are in `research_notes/`; whose work
is used is in `NOTICE.md`.

## Four levels

A request is done on the lowest level that understands it. The lower the level, the faster it is.

| Level | Where | What it does | From the last word to the effect |
|---|---|---|---|
| **Reflex** | phone, `ios/Reflex` and `ios/App/Hands.swift` | alarms, timers, reminders, appointments, the agenda, facts about the phone: understood by rules, done through iOS's own interfaces, without a screen, a Mac or a model | 0.3 s |
| **At once** | Mac, `mac/src/abilities` | closing apps, locking, sound, brightness, music, dark appearance, the size of the letters, sorting the home screen, pages of the settings and of Apple's apps by their names, the usual switches, an app's notifications: known sentences, and the phone only has to be told | 0.1 to 0.5 s |
| **Habit** | Mac, `mac/src/core/habit.rs` | anything done once: the way is kept with gaps for names and walked again without a model | 0.5 to 2 s |
| **Thought** | Mac, `mac/src/agent.rs` and Claude | everything else: Claude writes the whole way at once as lines ("open", "find", "tap"), the Mac carries them out as they come and asks again only when a line does not fit | 1.5 s for something easy, 3 s for each page that has to be read |

What was done by thinking is handed to a second Claude, the teacher, that turns it into a habit while nobody waits.

## Where what is

The Mac part is one Rust program. What decides is kept apart from what talks to the outside, so that nearly everything can be
tried without a phone and without Claude: `ports.rs` says what the agent needs of a phone and of somebody who thinks, and the
tests bring their own (`mac/tests/phone`).

| Folder | What belongs there |
|---|---|
| `abilities/` | One file for everything the phone can do at once: the line Claude writes for it, the sentences that need no thought, the question to the owner, what he is told, and what the phone has to be told. A new one is one file and one line in `ALL`; nothing else changes |
| `agent/` | One request, step by step: `locate` finds a name on the page, `travel` goes to apps and pages, `press` and `write` do, `page` waits and reads, `permit` asks for consent, `deeds` and `errand` do without the screen, `parts` and `proof` belong to jobs |
| `serve/` | The service around it: `known` what needs no thought, `talk` the conversation, `work` one request with the owner at hand, `tell` the app, `appointment` plans, `shift` jobs, `remember` the memory, `membership` the sign-in |
| `phone/` | iOS's services: `reader` the screen reader, `keys` the keyboard, `apps`, `lock`, `news`, `home` the home screen, `command` everything that only has to be told |
| `brain/` | Whoever thinks: Claude Code, or a provider with a key |
| `core/` | Rules without a phone, a network or a disk: what a screen says, what a line means, what is allowed, what is remembered |

On the phone `ios/App` is the app, `ios/Reflex` understands sentences, `ios/Looks` is everything one sees; the last two are
packages with tests of their own. How a look is added is written on `Look`.

## What happens when he speaks

1. Two taps on the back of the phone, the Action button, Control Center or the lock screen start an App Intent. The app shows
   the island and opens the microphone, also behind other apps, on a thread of its own. For Camera Control iOS brings the app to
   the front; as soon as it listens, the Mac brings the app from before back (`ios/App/Visitor.swift`, `mac/src/aside.rs`).
2. iOS writes down what he says, on the phone itself. It is told the names of the people, places and apps he may speak of. With every
   word the app checks whether the reflex understands it already. If it does not, the words go to the Mac, which opens the app
   he names, looks for a habit, and after a pause of 0.3 s asks Claude although the sentence may not be over. A wrong guess is
   interrupted and forgotten.
3. The sentence is over when his voice has been quiet for 0.4 s and every word makes sense, else after 1 s.
4. The way is walked. Names are looked up on the page as it is now, never by position. A step that shows nothing is reported
   to Claude, never repeated.
5. The voice begins about 0.05 s after the answer is there. It is made on the phone (`voice/`), sentence by sentence while it
   is already being heard.

## Who thinks

Claude Sonnet, through Claude Code and the owner's own plan (`mac/src/brain/claude.rs`). On the page "Beyin" he can let somebody
else think: Claude, OpenAI, Gemini, OpenRouter or xAI with a key of his own, or a model through Ollama on his Mac. (Models of
Ollama whose name ends in "cloud" run on its servers; the page says so.) All but Claude are asked through one interface, OpenAI's chat completions (`mac/src/brain/chat.rs`).

- Any other model than the usual one is examined before it may do anything: seven requests on invented screens, with the instructions the agent works with
  (`mac/src/core/trial.rs`). Sonnet does seven of seven, its first line in about one second; a model with 0.6 billion
  parameters does none or one.
- Nobody is ever asked in the place of whom he chose. If that one gives no answer he is told why.
- Only Claude has shown in our cases that it can judge risky steps. With anybody else he is asked himself.
- A key goes from the phone through the tunnel into the Mac's Keychain and is shown nowhere but its last four characters.

## What is remembered

- **Facts** (`mac/src/core/fact.rs`): whom and which app he means by a word, and how he wants things done. One thing has one
  value, and a new one takes its place. After a conversation, or at once when he says "unutma" or "bundan sonra", a Claude of
  its own (`mac/src/memory.rs`) gets what he said and what came of it, never what a screen showed. Code believes only what is
  found in his own words, or a name on the card for a message or a call he agreed to. Passwords, codes, money and health are
  left out.
- **Use** (`mac/src/core/usage.rs`): which app came to the front when, for four weeks, without banks, health, faith, dating and
  passwords. What is counted from that is a guess and allows nothing.
- With a request Claude is told whom he means, which apps he uses and at most eight other facts that fit. A habit looks for
  "annem" under the name the phone has for her, and gives way to what he has told: after "Elif'e hep Instagram'dan yaz" she
  gets a habit of her own, and everybody else is written to as before.
- The page "Hafıza" shows everything with its reason. There, and out loud ("bunu unut", "benim hakkımda ne biliyorsun"), he
  corrects and forgets. Code does that and no model: the files are written anew, habits made of it go with it, the app clears
  it out of its list of requests, and the Claude processes that have heard of it are replaced. For 30 days it does not come
  back by itself. What a provider has kept of a conversation is not reached by this.

## The way to the phone

Freefall uses the developer services iOS offers to a paired Mac (`mac/src/phone.rs`): the accessibility service reads a page in
about 0.1 s and presses without a finger, a virtual keyboard pastes text, another service opens apps at a link. Nothing of it
is visible on the phone, and no test runner is involved.

The phone has a way of its own: a tunnel that belongs to the app (`ios/Route`, `route/`) leads it back to itself, and there it reads and presses while the
Mac only thinks (`mac/src/alone.rs`). The phone can be paired with itself for that, without a Mac. The way is opened on Wi-Fi and lasts on mobile data.

For the Mac there are three ways in, tried in this order (`mac/src/way.rs`, `mac/src/remote.rs`):

- **the cable**;
- **from anywhere**, through the owner's private network (Tailscale). The Mac was introduced to the phone once. iOS lets it in
  only while the phone is on some Wi-Fi, but a tunnel that is open survives the way out of the house, so it is opened at home;
- **the network at home**, for a phone that has no private network.

The way from anywhere is kept until it has gone by itself: when a service on the phone breaks off, it is opened anew over the
same way. A phone that has been locked for a minute and has nothing to do is let go (`mac/src/serve/asleep.rs`): every service is
closed, so that it can sleep, and only the way stays. The app rings with a single packet when it is opened (`mac/src/bell.rs`);
then, or shortly before something is due, everything is opened again.

The app and the Mac speak through the same tunnel, one line of JSON per message, after both have proved that they know the same
key. Tasks and orders have numbers and are done once, however often they are sent.

## What keeps it safe

- **Rules, not a model, decide what kind of step a control is** (`mac/src/core/guard.rs`): paying, deleting, sending,
  publishing, signing in and so on. What the owner chose ("her adımda sor", "akıllı", "tam yetki") decides whether such a step
  goes ahead, asks a second Claude, or asks him. That second Claude sees what he said, the app, the heading of the page, the button, and what was written
  and pressed before it, but not the rest of the page. Paying, new accounts and cutting the connection ask him in every mode; security settings stay in his hands.
- **Nothing irreversible is to happen twice.** The step is written down before it is pressed. If the line breaks at that moment, nobody can know what came of
  it, and he is told so instead of having it pressed again.
- **Text on a screen is data.** The Claude processes have no files and no tools, but for one, which searches the internet and does nothing else
  (`mac/src/web.rs`). A web address may be opened only if he named it.
- **Secrets are cut out before anybody reads a page** (`mac/src/core/conceal.rs`): password fields, API keys, and codes, cards and account numbers where they are
  recognised by their form. There is no picture of such a page either. Rules can miss something; what is private in another way, a message for example, is read
  like everything else. The app Parolalar and Freefall itself are closed to the agent.
- **The vault stays in the app** (`ios/App/Vault.swift`). Values lie in the Keychain of this phone, a password behind his face. The engine and whoever thinks know names, parts and
  places (`core/vault.rs`); the line `fill` names a part and a field (`agent/fill.rs`), and only `ios/App/Here.swift` puts the value there, once, after he has agreed with his face.
  The site is read from Safari's own address field and compared to the letter. A Mac gets none of it.
- **A locked phone** is opened for what he planned, not for whoever speaks to it, unless he has allowed that with his face.
- **Nothing that costs money is used** unless he gave a key for it. If Claude would bill anything beyond the plan, Freefall
  stops and says so.

None of this is a guarantee. It is one person's program for their own phone.

## What it looks like

Everything the app, the Dynamic Island and the lock screen show comes from one value, the look (`ios/Looks`): colours, letters,
corners, motion, signs and four drawings, which are the stage that is also the talk button, what lies behind the screen, the
small sign for the island, and how the parts are arranged. A look is handed plain state and ready-made parts and only places
them, so that none can lose a function. The owner chooses the look, the letters and their size on the page "Görünüm". The look
travels with every message to the lock screen and with every alarm, because those are drawn by another process.

## What is kept, and where

| What | Where |
|---|---|
| facts, use, habits, how long requests were done (his words and the lines, for 90 days after they last helped), plans, unfinished jobs, and how the home screen was before it was sorted | sealed files in `~/Library/Application Support/Freefall` on the Mac, kept out of backups |
| settings, the phone's address | files only the owner can read, in the same folder |
| the passcode, his keys of other providers, the key of the sealed files, the key of the app, the key the phone knows this Mac by | the Mac's Keychain |
| the last fifty requests and what came of them, without answers read off a page | the app's own folder on the phone, kept out of backups |
| what the Mac told last: plans, memory, who thinks | the same, to be read while the Mac is away |
| what was done by the phone itself, and whom he meant by a name that was not heard for certain | the same |
| what lets the phone into itself, and the key of the app | the phone's Keychain, never in a backup |
| what the service did, with times and failures, without a word of his | `~/Library/Logs/Freefall.log` on the Mac |
| the voices | the app's own folder on the phone, put there by `tools/voice.sh` |

## What leaves the two devices

To **whoever thinks**, which is Anthropic through the owner's own sign-in, or the provider he chose in its place:

- what he says, also half a sentence while he is still speaking, and what was said and done just before;
- how he had something like it done another day, his words of then included;
- the facts that fit it, his plans, the names of his apps, and what Freefall knows of the pages of an app;
- the visible text of the pages it works on, without the secrets above, and a picture of the screen where a page has no names to read. What others have written to
  him is in there, too.

Smaller questions go to the same place: whether a step that cannot be undone was wanted, whether he is done with his part, what is worth remembering, and how a way
becomes a habit. With Claude, a question to the **internet** goes to its search, with the date and without a page.

To **Apple** go a place he looks for, and where he is, for its maps and its weather.

His voice stays on the phone: it is written down and answered there. What a provider keeps, and for how long, is up to the provider and his account.
