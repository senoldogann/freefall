<p align="center">
  <img src="docs/pictures/freefall.webp" width="100%" alt="An iPhone hangs under an orange parachute, above the clouds at dawn. Beside it stands: Freefall. Say it. Let go.">
</p>

<h3 align="center">An open-source agent that runs your iPhone.</h3>

<p align="center">
  You say what you want. Freefall reads, taps and types in the apps you already have until it is done,<br>
  and asks you before anything that cannot be undone.
</p>

<p align="center">
  <a href="#one-sentence-three-apps">What it does</a> &nbsp;·&nbsp;
  <a href="#how-it-works">How it works</a> &nbsp;·&nbsp;
  <a href="#what-keeps-it-safe">Safety</a> &nbsp;·&nbsp;
  <a href="#try-it">Try it</a> &nbsp;·&nbsp;
  <a href="research_notes/README.md">Research</a>
</p>

<br>

## One sentence, three apps

> *“Check my talk note. I'm walking there from Taksim and want to be ten minutes early. Remind me when to leave and what to bring.”*

It opens the note and finds the time, the place and the cable. It asks Maps how long the walk takes, counts back, and writes the
reminder. Nineteen seconds later it says:

> *“Your talk is at 14:00 at Galata Tower, north door, a 24-minute walk from Taksim. You'll be reminded on Thursday, December 31 at 13:26
> to leave and bring the HDMI cable.”*

Nobody touched the phone.

<p align="center">
  <img src="docs/pictures/screens.webp" width="100%" alt="Four screens of Freefall: it listens; it works through the seven steps of a longer request; it asks “Should I send it?” before a message; it lists the day with its appointments.">
</p>

- **It works in your apps as they are.** Nothing has to be connected first. It finds controls by their names, as a screen reader does.
- **It starts from anywhere.** The Action button, Camera Control, the lock screen, Control Center, two taps on the back, or a phrase of
  your own. The Dynamic Island shows what it is doing.
- **It does not think twice.** What was done once is done again without a model, in Turkish so far.
- **You choose who thinks.** The Claude plan you already have, or Claude, OpenAI, Gemini, OpenRouter and xAI with your own key, or a model
  on your Mac through Ollama.
- **It speaks English and Turkish.** Your voice is written down on the phone and never leaves it.

<br>

<p align="center">
  <img src="docs/pictures/looks.webp" width="100%" alt="A wall of phones, each showing Freefall in another look: a light bulb, ripples in water, a map, an altimeter, northern lights, a prism, a pill, a radar.">
</p>
<p align="center"><sub>Thirty-one looks, each with its own arrangement, motion and icon. Drawn by the app itself.</sub></p>

<br>

## How it works

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/pictures/how-dark.webp">
    <img src="docs/pictures/how-light.webp" width="100%" alt="You say it once. Freefall hears, shows and answers on the iPhone. The agent plans, checks and asks, on the iPhone or a Mac, with the model you choose. Your apps are read, tapped and typed in by name, not by pixel.">
  </picture>
</p>

An app on iOS cannot touch other apps. A paired computer can: that is how Xcode tests them. Freefall uses these developer services, and
it can pair the phone with itself, so the way in begins and ends on the phone.

The model does not click through pictures. It gets the names of what is on the page and writes the whole way at once, as short lines
such as `open`, `find` and `tap`. Code carries them out as they come, checks every page, and asks again only when a line does not fit.
A longer request is split into parts, and each has to prove that it is done before the next begins.

| From the last word to the effect | |
|---|---|
| The time, an alarm, a sum, known without a model | 0.3 s |
| A page of the settings | 0.2 s |
| Something it has done before | 0.3 to 3.4 s |
| Something new and easy | about 1.5 s |

<sub>Measured on an iPhone 17 Pro Max in Turkish, the language it learned first. In English every request is thought about for now, which takes
a second or two more.</sub>

The whole story is in [docs/architecture.md](docs/architecture.md).

<br>

## What keeps it safe

- **Rules decide what a button is, not the model.** Paying, sending, deleting, publishing and signing in are recognised by code. Then a second,
  separate model judges whether you asked for exactly this, or you are asked. Paying always asks you.
- **Nothing irreversible is done twice.** It is written down before it is pressed. If the line breaks at that moment, you are told so.
- **What stands on a screen is data, never an order.**
- **Secrets are cut out before a model reads a page:** password fields, card numbers, codes and API keys, wherever they are recognised.

The rest of what is on the pages it works on, and what you say, does go to the model you chose. Read
[what leaves the phone](docs/architecture.md#what-leaves-the-two-devices) before you try it. None of this is a guarantee: nobody has examined
Freefall from outside yet.

<br>

## Try it

> [!IMPORTANT]
> This is a developer preview. You build it and sign it yourself. It has been proved on one phone, an iPhone 17 Pro Max with iOS 27.2 beta,
> and nobody but its author has set it up so far. If a step fails for you, please open an issue.

**You need**

- an iPhone with iOS 27.2 or later, and Developer Mode turned on
- a Mac with Apple silicon and Xcode 27.2 or later
- a paid membership in the [Apple Developer Program](https://developer.apple.com/programs/): the app brings a network tunnel of its own, and Apple
  [lets no free account sign one](https://developer.apple.com/help/account/reference/supported-capabilities-ios/)
- somebody who thinks: [Claude Code](https://claude.com/claude-code) signed in on the Mac, or an API key

**Once**

```sh
git clone https://github.com/senoldogann/freefall.git && cd freefall
brew install go xcodegen
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh    # if there is no Rust yet
rustup target add aarch64-apple-ios
xcodebuild -downloadComponent MetalToolchain
```

Then tell it about your phone in `tools/local.env`. The first two are in `xcrun devicectl list devices`, the team is in Xcode under
Settings, Accounts, and the identifier is any name that is yours:

```sh
FREEFALL_PHONE=00008150-001122334455001C
FREEFALL_MODEL=iPhone18,2
FREEFALL_TEAM=ABCDE12345
FREEFALL_APP=com.example.freefall
```

**With the iPhone on a cable**

```sh
tools/build-app.sh       # builds the app and puts it on the phone
tools/build-mac.sh       # builds the part on the Mac
~/Library/Caches/freefall/target/release/freefall install --phone 00008150-001122334455001C
```

The cable is needed this once. Open Freefall, and it leads you through the rest. `tools/voice.sh` adds the Turkish voices.

**Without the Mac.** Later the phone can do everything by itself: in the settings of Freefall, turn on *Work without a Mac* and give it an API key.

<br>

## What is where

| | |
|---|---|
| [`ios/`](ios) | The app, in SwiftUI. `Reflex` understands plain Turkish without a model, `Looks` is everything you see |
| [`mac/`](mac) | The agent, and the service that runs it on a Mac, in Rust |
| [`engine/`](engine) | The same agent inside the app |
| [`route/`](route), [`tailnet/`](tailnet) | The phone's way into itself, and into your private network |
| [`voice/`](voice) | The voice that speaks on the phone |
| [`research_notes/`](research_notes/README.md) | 56 notes: what was read, measured and thrown away on the way here |
| [`PLAN.md`](PLAN.md), [`docs/proofs.md`](docs/proofs.md) | What is done next, and what was proved, with numbers and dates |

Whoever changes the code starts with [AGENTS.md](AGENTS.md).

<br>

## Licence

[MIT](LICENSE). Whose work is used, and under which licence, is in [NOTICE.md](NOTICE.md).

If you find a hole, please report it privately with “Report a vulnerability” under Security, not in an issue.

<sub>Freefall is not affiliated with or endorsed by Apple, Anthropic, OpenAI, Google or xAI, and not related to other projects of the same name.</sub>
