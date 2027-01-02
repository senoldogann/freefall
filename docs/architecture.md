# Freefall: how it works

Freefall operates your iPhone: you say what you want, the phone does it and answers. You build and sign it yourself. It is not an App Store app,
and it needs a phone with iOS 27.2 and Developer Mode turned on. A free Apple account signs it for use at home with a Mac; the tunnel, and with it the way outside
and the phone without a Mac, takes a paid developer account. Beyond that it costs nothing on a Claude plan that you already have; with an API key you
pay the provider for what you use. How to set it up is in [`setup.md`](setup.md).

What comes next stands in [`PLAN.md`](../PLAN.md), what was proved in [`docs/proofs.md`](proofs.md); the sources behind the decisions are in
[`research_notes/`](../research_notes/README.md); whose work is used is in [`NOTICE.md`](../NOTICE.md). "The owner" in the code and in those files is whoever
the phone belongs to: you.

## Four levels

A request is done on the lowest level that understands it. The lower the level, the faster it is. The first three understand Turkish and English.

| Level | Where | What it does | From the last word to the effect |
|---|---|---|---|
| **Reflex** | phone, `ios/Reflex` and `ios/App/Hands.swift` | alarms, timers, reminders, appointments, the agenda, facts about the phone: understood by rules, done through iOS's own interfaces, without a screen, a Mac or a model | 0.3 s |
| **At once** | `mac/src/abilities` | closing apps, locking, sound, brightness, music, dark appearance, the size of the letters, sorting the home screen, pages of the settings and of Apple's apps by their names, the usual switches, an app's notifications: known sentences, and the phone only has to be told | 0.1 to 0.5 s |
| **Habit** | `mac/src/core/habit.rs` | anything done once: the way is kept with gaps for names and walked again without a model | 0.3 to 3.4 s |
| **Thought** | `mac/src/agent.rs` and a model | everything else: the model writes the whole way at once as lines ("open", "find", "tap"), code carries them out as they come and asks again only when a line does not fit | 1.5 s for something easy, 3 s for each page that has to be read |

What was done by thinking is handed to a second model, the teacher, that turns it into a habit while nobody waits.

## With a Mac, or without one

The agent is one Rust library. It runs in the service on your Mac (`mac/src/serve`), or inside the app (`engine/`, `mac/src/here.rs`). Both use the same rules, the same
questions and the same book of what was done. In the app it needs an API key, because a subscription cannot be used there; and it is the younger of the two. Where this
page says "the Mac", it means the first way.

## What is where

What decides is kept apart from what talks to the outside, so that nearly everything can be tried without a phone and without a model: `ports.rs` says what the
agent needs of a phone and of a model, and the tests bring their own (`mac/tests/phone`).

| Folder in `mac/src` | What belongs there |
|---|---|
| `abilities/` | One file for everything the phone can do at once: the line the model writes for it, the sentences that need no thought, the question before it, what you are told, and what the phone has to be told. A new one is one file and one line in `ALL`; nothing else changes |
| `agent/` | One request, step by step: `locate` finds a name on the page, `travel` goes to apps and pages, `press` and `write` do, `page` waits and reads, `permit` asks for consent, `deeds` and `errand` do without the screen, `parts` and `proof` belong to jobs |
| `serve/` | The service around it: `known` what needs no thought, `talk` the conversation, `work` one request while you are there, `tell` the app, `appointment` plans, `shift` jobs, `remember` the memory, `membership` the sign-in |
| `phone/` | iOS's services: `reader` the screen reader, `keys` the keyboard, `apps`, `lock`, `news`, `home` the home screen, `command` everything that only has to be told |
| `brain/` | Whoever thinks: Claude Code, or a provider with a key |
| `core/` | Rules without a phone, a network or a disk: what a screen says, what a line means, what is allowed, what is remembered |

On the phone `ios/App` is the app, `ios/Reflex` understands sentences, and `ios/Looks` is everything you see; the last two are packages with tests of their own. How a
look is added is written on `Look`.

## What happens when you speak

1. Two taps on the back of the phone, the Action button, Control Center or the lock screen start an App Intent. The app shows the island and opens the
   microphone, also behind other apps, on a thread of its own. For Camera Control iOS brings the app to the front; as soon as it listens, the app from before is
   brought back (`ios/App/Visitor.swift`, `mac/src/aside.rs`).
2. iOS writes down what you say, on the phone itself. It is told the names of the people, places and apps you may speak of. With every word the app checks whether
   the reflex understands it already. If it does not, the words go to the agent, which opens the app you name, looks for a habit, and after a pause of 0.3 s asks
   the model although the sentence may not be over. A wrong guess is interrupted and forgotten.
3. The sentence is over when your voice has been quiet for 0.4 s and every word makes sense, else after 1 s.
4. The way is walked. Names are looked up on the page as it is now, never by position. A step that shows nothing is reported to the model, never repeated.
5. The voice begins about 0.05 s after the answer is there. The Turkish one is made on the phone (`voice/`), sentence by sentence while it is already being heard. In
   English the voice of iOS speaks.

## Chats

Every request stands in a chat with all that was said, done, asked and told in it (`ios/App/Chats.swift`), and whoever thinks hears what was said before in that chat and in no other. What he says
behind other apps goes on with the last chat for five minutes, then it begins a new one.

- A new request ends nothing. What is under way goes on behind it, or the new one waits in the line (`ios/App/RequestBehind.swift`); what the phone does by itself is done at once beside it.
- Up to three requests are done at once, each with a mind, a judge and a line of its own. One of them has the screen (`mac/src/here/turns.rs`) and keeps it until it is done, rests or opens another app; the
  others think, search or have the app do something meanwhile. All write into one book (`mac/src/here/desk.rs`), so that none of them does again what another one has done. Inside the app that is
  `engine/src/lib.rs`. On a Mac the first request goes the way a single one always went, and what comes while the screen is taken goes beside it (`mac/src/serve/beside.rs`). A Mac that reaches the phone only
  through the app, on mobile data, does one after the other, and the app keeps the line.
- What is added to a request with "+" goes to whoever does it, inside the app or on the Mac, and never to a disk or into a log. Whoever thinks looks at the pictures once and writes down what they show, and
  only these words go along with the request, as content of others. Inside the app that is `read` in `engine/src/lib.rs`; on a Mac the request stands in the line meanwhile (`Beside::has_it_read`).
- A request may ask up to three helpers (`mac/src/agent/helpers.rs`): they only search the internet, for at most 90 s, and hand what they found to each other and to the one who asked.
- A question is answered with its keys or in words. Words agree to nothing: the step is not taken, and the agent hears them and goes on. What is written into a request that is under way reaches
  the agent with its next look, and until then nothing is done that cannot be undone.
- An answer appears while it is written. Only its own row follows it, and of its text only the last paragraph is laid out again (`ios/Looks/Sources/Looks/Chats/Page`).

## Who thinks

Claude Sonnet, through Claude Code and your own plan (`mac/src/brain/claude.rs`). You can choose another one: any other Claude of your plan, Claude, OpenAI, Gemini, OpenRouter or
xAI with a key of your own, or a model through Ollama on your Mac. (Models of Ollama whose name ends in "cloud" run on its servers; the page says so.) All but Claude are
asked through one interface, OpenAI's chat completions (`mac/src/brain/chat.rs`).

- Every model that stands in the list of its provider can be chosen at once. Which Claudes there are, and how much each can be told to think, Claude Code says by itself; until it has, three that are
  known stand there.
- How much it thinks is yours to choose where a model takes that. Only whoever does a request thinks so much about it. Whoever judges a step, hears what you answer, searches, remembers or teaches
  stays at a little, or every step would wait for them.
- A model can be examined on the Mac before you trust it: seven requests on invented screens, with the instructions the agent works with (`mac/src/core/trial.rs`). Sonnet does seven of seven, its
  first line in about one second; a model with 0.6 billion parameters does none or one. How the Claudes do is in
  [`research_notes/2027-01-02-every-claude.md`](../research_notes/2027-01-02-every-claude.md).
- Nobody else is ever asked in place of the one you chose. If that one gives no answer, you are told why.
- Only Claude has shown in our cases that it can judge risky steps. With any other model you are asked yourself, unless you gave full trust.
- A key goes from the phone through the tunnel into the Mac's Keychain, or stays in the phone's own, and is shown nowhere but its last four characters.

## What is remembered

- **Facts** (`mac/src/core/fact.rs`): whom and which app you mean by a word, and how you want things done. One thing has one value, and a new one takes its place. After a
  conversation, or at once when you ask for it, a Claude of its own (`mac/src/memory.rs`) gets what you said and what came of it, never what a screen showed. Code
  believes only what is found in your own words, or a name on the card for a message or a call you agreed to. Passwords, codes, money and health are left out.
- **Use** (`mac/src/core/usage.rs`): which app came to the front when, for four weeks, without banks, health, faith, dating and passwords. What is counted from that
  is a guess and allows nothing.
- With a request the model is told whom you mean, which apps you use and at most eight other facts that fit. A fact fits by its own words, and by up to twelve others with which
  you might ask for something where it matters, such as "latte" for how you take your coffee. The same Claude writes them down, a few for older facts after each conversation.
  They are told to no model and go with their fact. A habit looks for "mom" under the name the phone has for her, and gives way to what you have said: after "always write to
  Emma on Instagram" she gets a habit of her own, and everybody else is written to as before.
- The page "Memory" shows everything with its reason. There, and out loud ("forget that", "what do you know about me"), you correct and forget. Code does that and no
  model: the files are written anew, habits made of it go with it, the app clears it out of its list of requests, and the models that have heard of it are replaced. For
  30 days it does not come back by itself. What a provider has kept of a conversation is not reached by this.

## The way to the phone

Freefall uses the developer services that iOS offers to a paired computer (`mac/src/phone.rs`): the accessibility service reads a page in about 0.1 s and presses without a
finger, a virtual keyboard pastes text, another service opens apps at a link. Nothing of it is visible on the phone, and no test runner is involved.

The phone has a way of its own: a tunnel that belongs to the app (`ios/Route`, `route/`) leads it back to itself, and there it reads and presses by itself
(`mac/src/alone.rs`). The phone can be paired with itself for that, without a Mac. The way is opened on Wi-Fi and lasts on mobile data.

For the Mac there are three ways in, tried in this order (`mac/src/way.rs`, `mac/src/remote.rs`):

- **the cable**;
- **from anywhere**, through your private network (Tailscale). The Mac was introduced to the phone once. iOS lets it in only while the phone is on some Wi-Fi, but a tunnel
  that is open survives the way out of the house, so it is opened at home;
- **the network at home**, for a phone that has no private network.

The way from anywhere is kept until it has gone by itself: when a service on the phone breaks off, it is opened anew over the same way. A phone that has been locked for a
minute and has nothing to do is let go (`mac/src/serve/asleep.rs`): every service is closed, so that it can sleep, and only the way stays. The app rings with a single packet
when it is opened (`mac/src/bell.rs`); then, or shortly before something is due, everything is opened again.

The app and the Mac speak through the same tunnel, one line of JSON per message, after both have proved that they know the same key. Tasks and orders have numbers and are done
once, however often they are sent.

## What keeps it safe

- **Rules, not a model, decide what kind of step a control is** (`mac/src/core/guard.rs`): paying, deleting, sending, publishing, signing in and so on. What you chose on the
  page "How much should I ask?" decides whether such a step goes ahead, asks a second Claude, or asks you:

  | | Always ask | Smart, the usual one | Full trust |
  |---|---|---|---|
  | Paying, opening or closing an account, cutting the connection | asks you | asks you | asks you |
  | Publishing, installing an app, giving a permission | asks you | asks you | goes ahead, unless it is clearly not what you asked for |
  | Sending, deleting, calling, following, signing in, planning | asks you | a second Claude judges, and asks you if it is not sure | goes ahead, unless it is clearly not what you asked for |
  | Security settings | your hand only | your hand only | your hand only |

  That second Claude sees what you said, the app, the heading of the page, the button, and what was written and pressed before it, but not the rest of the page.
- **Nothing irreversible is to happen twice.** The step is written down before it is pressed. If the line breaks at that moment, nobody can know what came of it, and you are
  told so instead of having it pressed again.
- **Text on a screen is data.** The models have no files and no tools, but for one, which searches the internet and does nothing else (`mac/src/web.rs`). A web address may be opened
  only if you named it.
- **Secrets are cut out before anybody reads a page** (`mac/src/core/conceal.rs`): password fields, API keys, and codes, cards and account numbers where they are recognised by
  their form. There is no picture of such a page either. Rules can miss something; what is private in another way, a message for example, is read like everything
  else. The Passwords app and Freefall itself are closed to the agent.
- **The vault stays in the app** (`ios/App/Vault.swift`). Values lie in the Keychain of this phone, a password behind your face. The agent and the model know names, parts and places
  (`core/vault.rs`); the line `fill` names a part and a field (`agent/fill.rs`), and only `ios/App/Here.swift` puts the value there, once, after you have agreed with your
  face. The site is read from Safari's own address field and compared to the letter. A Mac gets none of it.
- **A locked phone** is opened for what you planned, not for whoever speaks to it, unless you have allowed that with your face.
- **Nothing that costs money is used** unless you gave a key for it. If Claude would bill anything beyond the plan, Freefall stops and says so.

None of this is a guarantee, and nobody has examined it from outside.

## Other programs on the Mac

`freefall mcp` is an MCP server over standard input and output with one tool, `ask_iphone`, which Claude Code, Cursor and others can start (`mac/src/mcp.rs`). It passes the request
to the running service over its socket, and the service does it like a request of yours (`mac/src/programs.rs`). A program is not you, and it may be passing on what a web page told it:

- It is off until you say `freefall agents on` on this Mac, and off again after `freefall agents off`.
- Whatever cannot be undone is asked on the phone, also under full trust, and the question names the program. No second Claude decides in your place. Without your yes it is not done.
- Telling is one of those things. A program that has read a hostile page could ask for the last message from your bank and carry it away, and nothing on the phone would change. So an
  answer goes back only with your yes to the very sentence, which the card shows. You see the answer in the app either way.
- Of something that was done the program hears only "Done.", and of something that was not, one of a few fixed sentences. What the model wrote about it, which could hold anything it has read,
  and the reason are for you alone.
- Because you said nothing, codes stay hidden from the model, no alarm is taken away, and a web address is opened only if it is one of those that always may be.
- A locked phone stays locked. While you speak, a request or job of yours is under way or something planned is due, it answers "busy". So it does while a call may be on the screen:
  FaceTime, Phone or WhatsApp is in front, or the call page of iOS. All of WhatsApp counts, because which of its pages is open is not known without reading the screen. If you call
  Freefall, yours goes first and the other one ends.
- The island and the list of past requests show it with the name the program gave itself. That name is a claim; nothing is decided by it.
- Nothing is learned from it, it cannot plan or touch the memory, it does not become a job of several parts, and its words go into no log.

What it may without your yes: what you may ask for that needs none, such as alarms, reminders, appointments and opening apps. So switch it on only for programs you would hand your open
phone to for that. `freefall agents` says whether it is on. It is no wall against a program that can already run commands on your Mac: that one could switch it on itself. An app on the
phone that is too old to show it is asked to be updated, and nothing is done.

## What it looks like

Everything the app, the Dynamic Island and the lock screen show comes from one value, the look (`ios/Looks`): colours, letters, corners, motion, signs and four drawings, which
are the stage that is also the talk button, what lies behind the screen, the small sign for the island, and how the parts are arranged. A look is handed plain state and ready-made
parts and only places them, so that none can lose a function. You choose the look, the letters and their size on the page "Appearance". The look travels with every message
to the lock screen and with every alarm, because those are drawn by another process.

## What is kept, and where

| What | Where |
|---|---|
| facts, use, habits, how long requests were done (your words and the lines, for 90 days after they last helped), plans, unfinished jobs, and how the home screen was before it was sorted | sealed files in `~/Library/Application Support/Freefall` on the Mac, kept out of backups |
| settings, the phone's address | files only you can read, in the same folder |
| the passcode, if you gave it, your keys of other providers, the key of the sealed files, the key of the app, the key the phone knows this Mac by | the Mac's Keychain |
| every chat, also what was read off a page for you, and the pictures the agent has looked at; the newest 200, pictures of the newest 30, until you delete them | sealed files in the app's own folder on the phone, kept out of backups; the key is made of one in the phone's Keychain |
| what the Mac told last: plans, memory, who thinks | the same, to be read while the Mac is away |
| what was done by the phone itself, and whom you meant by a name that was not heard for certain | the same |
| what lets the phone into itself, and the key of the app | the phone's Keychain, never in a backup |
| what the service did, with times and failures, without a word of yours | `~/Library/Logs/Freefall.log` on the Mac |
| the Turkish voices | the app's own folder on the phone, put there by `tools/voice.sh` |

## What leaves your devices

To **whoever thinks**, which is Anthropic through your own sign-in, or the provider you chose in its place:

- what you say, also half a sentence while you are still speaking, and the last six things that were said and answered in the same chat;
- **what anybody says in the room for up to thirty seconds after an answer.** You can go on talking then without calling it again, and only whoever thinks can tell whether it was meant for the phone.
  "For 30 seconds after an answer" on the page "Voice" of the settings turns that off;
- how something like it was done another day, your words of then included;
- the facts that fit it, your plans, the names of your apps, and what Freefall knows of the pages of an app;
- the visible text of the pages it works on, without the secrets above, and a picture of the screen where a page has no names to read. What others have written to you is in there, too.

Smaller questions go to the same place: whether a step that cannot be undone was wanted, whether you are done with your part, what is worth remembering, and how a way becomes a
habit. A question for the **internet** goes to the search of the one who thinks, with the date and without a page.

To **Apple** go a place you look for, and where you are, for its maps and its weather.

Your voice stays on the phone: it is written down and answered there. What a provider keeps, and for how long, is up to the provider and your account.
