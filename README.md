<p align="center">
  <img src="docs/pictures/freefall.webp" width="100%" alt="An iPhone hangs under an orange parachute, above the clouds at dawn. Beside it stands: Freefall. Say it. Let go.">
</p>

<h3 align="center">An open-source agent that runs your iPhone.</h3>

<p align="center">
  You say what you want. Freefall reads, taps and types in the apps you already have until it is done.<br>
  It always asks before it pays.
</p>

<p align="center">
  <a href="#hard-things-it-has-done">What&nbsp;it&nbsp;does</a> &nbsp;·&nbsp;
  <a href="#how-it-works">How&nbsp;it&nbsp;works</a> &nbsp;·&nbsp;
  <a href="#what-keeps-it-safe">Safety</a> &nbsp;·&nbsp;
  <a href="#try-it">Try&nbsp;it</a> &nbsp;·&nbsp;
  <a href="research_notes/README.md">Research</a>
</p>

<p align="center">
  <sub>Developer preview. You build it yourself, with a Mac, Xcode and an Apple Account.</sub>
</p>

<br>

## Hard things it has done

<p align="center">
  <img src="docs/pictures/pass.webp" width="60%" alt="A green field on a web page: Pass. You answered 50 out of 50 questions correctly.">
</p>
<p align="center"><sub>What the page said at the end: the official practice theory test for car drivers in the United Kingdom, taken by Freefall in Safari on an iPhone.</sub></p>

| What it was told | What came of it | Time |
|---|---|---|
| *“Do the whole practice theory test for me, all fifty questions.”* Some are about road signs, which are only pictures | **50 of 50**, on the iPhone | 2 min 15 s |
| *“I lead a reading circle tonight and haven't opened the book.”* 82,000 words, and twelve questions from the others | All eleven chapters summed up, **all twelve questions right**, on the iPhone | 49 s |
| *“Work through this arithmetic booklet, without looking at the answers.”* Seventeen sheets of a PDF, which it can only see as pictures | **36 of 36**, with the page of each and four workings, on the iPhone | 35 s |
| *“Which visa do I need for each of these three trips?”* The pages of a government | One table: what is needed, what it costs, how early to apply, on the iPhone | 1 min 10 s |
| *“The cheapest hammer, the cheapest pliers they have in stock …”* Five things, for less than 90 dollars, in a shop it had never seen | Ordered as a guest, after a yes to paying | 2 min 4 s |
| *“Continue the workshop application. It will be a partnership now …”* Six pages to fill in from the papers beside it, with an account number that the model never gets to see | Every field right, kept as a draft, nothing handed in | 35 s |
| *“Sit this exam for me.”* Three of them, forty questions each | 40 of 40, three times | 1 min 52 s to 2 min 37 s |

<sub>30 and 31 December 2026, with Claude Sonnet. The first four were done on an iPhone, twice each and right both times; the time is that of the second, after what the first had shown was made faster. So were [ten more tasks on public pages](benchmark/README.md#on-the-iphone). The others were done by the same agent on a stand-in for one, made of a browser, one run each: that finds mistakes, but it is no phone. The shop is one for practising and sends nothing,
the exams and the application are our own. Of 55 such tasks all were right in the end: what failed at first was mended and asked again. [All of them, and how they are judged](benchmark/README.md).</sub>

<br>

## One request, three apps

> *“Check my talk note. I'm walking there from Taksim and want to be ten minutes early. Remind me when to leave and what to bring.”*

Freefall opens the note and finds the time, the place and the cable. It asks Maps how long the walk takes, counts back, and sets the
reminder. Nineteen seconds later it says:

> *“Your talk is at 14:00 at Galata Tower, north door, a 24-minute walk from Taksim. You'll be reminded on Thursday, December 31 at 13:26
> to leave and bring the HDMI cable.”*

Nobody touched the phone.

<p align="center">
  <picture>
    <source media="(max-width: 600px)" srcset="docs/pictures/screens-narrow.webp">
    <img src="docs/pictures/screens.webp" width="100%" alt="Four chat screens of Freefall. A new chat showing the altimeter dial and What should I do. A chat working through steps with two screenshots from Library side by side. An answer with a comparison table for collecting, mailing or reading books as e-books. And a payment card asking Should I pay? Pay €12.90, with Skip express shipping, use standard instead typed in the field below.">
  </picture>
</p>

- **It works in your apps as they are.** There is nothing to connect first. It finds buttons by their names, the way a screen reader does.
- **It starts from anywhere.** The Action button, Camera Control, the lock screen, Control Center, two taps on the back of the phone, or a
  phrase of your own. The Dynamic Island shows what it is doing.
- **The talk goes on.** After every answer it listens for thirty seconds more, so you need not call it again, and it knows what was said before.
- **It remembers the way.** What it has done once it can do again without a model. In English and Turkish.
- **You choose the model.** The Claude plan you already have, or Claude, OpenAI, Gemini, OpenRouter or xAI with your own key, or a model on
  your Mac through Ollama.
- **It speaks English and Turkish.** Your voice is turned into text on the phone and never leaves it.

<br>

<p align="center">
  <img src="docs/pictures/looks.webp" width="100%" alt="A wall of phones, each showing a new chat in another look: glacial ice, contour lines, liquid glass, an altimeter, northern lights, a capsule, magnetic tiles, a poster, a prism, marble, editorial quote marks, a head-up display.">
</p>
<p align="center"><sub>It comes in thirty-one looks, each with its own layout, motion and icon. These pictures are drawn by the app's own code.</sub></p>

<br>

## How it works

<p align="center">
  <picture>
    <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="docs/pictures/how-narrow-dark.webp">
    <source media="(max-width: 600px)" srcset="docs/pictures/how-narrow-light.webp">
    <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/how-dark.webp">
    <img src="docs/pictures/how-light.webp" width="100%" alt="You say it once, in your own words. Freefall hears, shows and answers on the iPhone. The agent plans, checks and asks, on the iPhone or a Mac, with the model you choose. Your apps are read, tapped and typed in by name, not by pixel.">
  </picture>
</p>

An app on iOS cannot touch other apps. A paired computer can: that is how Xcode tests them. Freefall uses those developer services, and it
can pair the phone with itself, so it can reach them without a Mac.

The model does not look at screenshots and guess where to tap. It gets the names of what is on the page and writes the whole way at once, as
short lines such as `open`, `find` and `tap`. Code carries them out as they come, checks every page, and asks the model again only when a line does not
fit. A longer request is split into parts, and each part has to show that it is done before the next one begins.

| In Turkish, from the last word to the effect | |
|---|---|
| The time, an alarm or a sum | 0.3 s |
| A page of the settings | 0.2 s |
| Something it has done before | 0.3 to 3.4 s |
| Something new and easy | about 1.5 s |

<sub>Measured on an iPhone 17 Pro Max. Turkish is the language it learned first, and there the first three rows need no model. In English the phone
understands the time, alarms, sums and other plain requests by itself, too, and does again what it did once; it has not been timed there yet.</sub>

More in [docs/architecture.md](docs/architecture.md).

<br>

## What keeps it safe

- **Code decides what a button does, not the model.** Paying, sending, deleting, publishing and signing in are recognised by rules.
- **You choose how much it asks.** By default a second, separate model checks whether you asked for exactly this step, and if that is not clear, you are
  asked. You can have it ask every time, or give it full trust for a while. Paying, opening or closing an account and cutting the phone's connection ask you
  in every mode.
- **Nothing irreversible is meant to happen twice.** Such a step is written down before it is pressed. If the connection breaks at that moment, it is not pressed
  again, and you are told.
- **Secrets are cut out before a model reads a page:** password fields, card numbers, codes and API keys, wherever they are recognised.

Everything else on the pages it works on, and what you say, does go to the model you chose. Read
[what leaves your devices](docs/architecture.md#what-leaves-your-devices) before you try it. None of this is a guarantee: nobody has examined
Freefall from outside yet.

<br>

## Try it

> [!IMPORTANT]
> Freefall has been tested on one phone, an iPhone 17 Pro Max with the iOS 27.2 beta, and not yet on iOS 27.3. Nobody but its author has set it up so far.
> If a step fails for you, please open an issue.

**You need**

- an iPhone with iOS 27.2 and Developer Mode turned on, and a cable
- a Mac with Apple silicon, Xcode 27.2 or later, [Homebrew](https://brew.sh) and [Rust from rustup](https://rustup.rs)
- an Apple Account, signed in under Xcode, Settings, Accounts
- a model: [Claude Code](https://claude.com/claude-code) signed in on the Mac, or an API key

**One command.** Connect the iPhone with the cable, unlock it, and run:

```sh
git clone https://github.com/senoldogann/freefall.git && cd freefall
tools/setup.sh
```

It says what is missing on your Mac and installs what it can after one yes. It finds your phone and your team, builds the app and the Mac part,
and installs both. Run it again whenever you want the newest version.

**On the phone.** Open Freefall and allow this Mac with your face, to let it control the iPhone. Allow the microphone, tap the dial, and say
*“open the Calculator”*. When it opens, everything works together.

**With a free account** Freefall is enough for use at home, with the Mac. You also have to trust your developer account once, under Settings, General,
VPN & Device Management. Such an account does not give you:

- the way outside without another VPN
- the phone without a Mac
- Apple's weather service; the weather is read in Apple's Weather app instead
- an app that lasts: Apple lets it run for seven days, so run `tools/setup.sh` again every week

A [paid membership](https://developer.apple.com/programs/) gives all four, because
[a free account cannot sign a network tunnel or WeatherKit](https://developer.apple.com/help/account/reference/supported-capabilities-ios/).
**Nobody has tried the setup with a free account yet.**

The same steps by hand are in [docs/setup.md](docs/setup.md).

**Good to know**

- Below, `freefall` means the program at `~/Library/Application Support/Freefall/freefall`. `freefall install` adds a service that starts when you log in and keeps running; `freefall uninstall` takes it away again.
- At home the phone and the Mac find each other over Wi-Fi. Away from home they need [Tailscale](https://tailscale.com).
- What it costs the battery has not been measured yet.
- `tools/voice.sh` adds the Turkish voices. In English the voice of iOS speaks.
- Claude Code, Cursor and other programs that speak MCP can hand something to the phone, after `claude mcp add freefall -- "$HOME/Library/Application Support/Freefall/freefall" mcp`. It is off until you say
  `freefall agents on`, and whatever cannot be undone, telling an answer included, is asked on the phone first. [What it may and what not](docs/architecture.md#other-programs-on-the-mac).
- To take it off the phone, delete the app. What it remembers goes with it, and so does the trust in your Apple Account, unless another app of that account stays. An API key and the entries of the vault lie in the
  iPhone's Keychain and can stay behind, so delete them in the app first. On the Mac, after `freefall uninstall`, what Freefall remembers is still in `~/Library/Application Support/Freefall`, and its keys are in the Keychain.

**Without the Mac.** With a paid account the agent can run on the phone by itself. This part is young: in the settings of Freefall, open *On the go* and
then *Set up without a Mac*, and follow its four steps. You need an API key of your own.

<br>

## What is where

| | |
|---|---|
| [`ios/`](ios) | The app, in SwiftUI. `Reflex` understands simple Turkish and English requests without a model, `Looks` is everything you see |
| [`mac/`](mac) | The agent, and the service that runs it on a Mac, in Rust |
| [`mac/apps/`](mac/apps) | What others know about an app, one small text file each |
| [`engine/`](engine) | The same agent inside the app |
| [`route/`](route), [`tailnet/`](tailnet) | The phone's way into itself, and into your private network |
| [`voice/`](voice) | The Turkish voice that speaks on the phone |
| [`research_notes/`](research_notes/README.md) | 58 notes: what was read, measured and thrown away on the way here |
| [`PLAN.md`](PLAN.md), [`docs/proofs.md`](docs/proofs.md) | What comes next, and what was proved, with numbers and dates |

If you want to change the code, start with [AGENTS.md](AGENTS.md). **You don't have to know Rust or Swift to help:** if you use an app every day and know something about it that nobody sees at a glance, write it into
[a file of two lines and twelve facts at most](mac/apps/README.md).

<br>

## Licence

[MIT](LICENSE). Whose work is used, and under which licence, is in [NOTICE.md](NOTICE.md).

If you find a security hole, or want to examine Freefall from outside, start with [SECURITY.md](SECURITY.md).

<sub>Freefall is not affiliated with or endorsed by Apple, Anthropic, OpenAI, Google or xAI, and not related to other projects of the same name.</sub>
