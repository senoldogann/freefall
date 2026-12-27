# No computer at all, and for others than the owner (2026-12-27)

The owner's wish: install it, set it up and use it with nothing but an iPhone, in English too, on phones that are named. What is known and what is not.

## What needs a computer today, and what would take its place

| Today on the Mac | In its place | How sure |
|---|---|---|
| Installing the app, signed for development | TestFlight: up to 10,000 external testers, the first build goes through App Review (developer.apple.com/testflight) | Mobile Dive does it with the same kind of access to the phone (its README and TestFlight link) |
| Introducing the Mac to the phone | The app introduces itself: it plays the computer over Bonjour, the owner approves under Developer Mode (Mobile Dive, `iOS/App/SelfPair.swift`, `iOS/Native/Pair.rs`) | Seen by them; the responder is in the library we use (idevice, `remote_pairing/responder.rs`). Not tried by us |
| Developer Mode, which Xcode makes visible | It may appear while an app waits to be paired | **Unproved** for a phone that never saw a Mac: Mobile Dive says so itself (`Docs/Investigations.md`, "Still unverified") |
| Apple's developer image, put there by Xcode | The app fetches it, Apple signs it for this phone over HTTPS (`iOS/Native/Image.rs`) | Seen by them on one iPhone 18 Pro |
| Reading and pressing | Through the app's own tunnel | Ours, proved on the phone 2026-12-26 (PLAN, N1) |
| Agent, habits, memory, plans, jobs | The same Rust code on the phone: `route/` already compiles the whole crate `mac/` for iOS | Compiles; whether it lives within the memory and the sleep of iOS is not measured |
| Thinking, with the Claude plan on the Mac | Claude directly from the phone with a key or credits (N2, built, never tried with a real key), another provider with a key, later Apple's own model for what is simple | The plan's sign-in is not copied into the app. So somebody pays for the thinking, and who that is has to be decided |

The order that costs the least if something fails: first what could end it all (a phone that never saw a Mac; the review for TestFlight), then the brain on the
phone, then the rest.

## The brain on the phone: where it may live (researched for steps c and d, nothing tried yet)

- **In the app, not in the packet tunnel.** Apple's technote rules out hosting other work in a tunnel provider
  (developer.apple.com/documentation/technotes/tn3120-expected-use-cases-for-network-extension-packet-tunnel-providers), and one developer
  of Apple named 50 MiB as its limit on iOS 15 and 16 (developer.apple.com/forums/thread/73148). That is no promise for iOS 27.
- **What he starts is finished, what is suspended goes on later.** A suspended app runs nothing. `BGContinuedProcessingTask` (iOS 26) lets a
  task that he started go on, visibly, with progress and a way to stop it; `BGProcessingTask` runs when iOS likes, so it is no clock
  (developer.apple.com/videos/play/wwdc2025/227). A planned job can therefore remind him at its time, but nothing found promises that it
  runs then on a phone without a Mac. Freefall's own tunnel stays open on a locked phone (measured 2026-12-26); whether that is enough to
  wake the app is the question of the first trial.
- **What is there already helps.** The ledger of jobs writes down what cannot be undone before it is done, so a job that iOS ends in the
  middle is not repeated. Of the service, only the parts that look for the phone and watch the sign-in on the Mac have no use there.
- **Keys and memory** lie in the Keychain and in protected files of this phone alone. While it is locked they may not be readable: then work
  waits, nothing is made anew and nothing is weakened.

Two trials decide, both on the real phone with made-up data: (1) a visible job of three steps, the phone locked for 5 to 10 min in the
middle: finished once, or honestly stopped and gone on with, never twice. (2) An hour of ordinary use with the memory of app and tunnel
written down, and after a lock and an end by iOS everything still there.

## Would Apple let it through (step b, researched 2026-12-27)

| Way | What Apple writes | What is there | Our chance |
|---|---|---|---|
| TestFlight, external | The first build of a version is reviewed; 10,000 testers, 90 days for each build (developer.apple.com/help/app-store-connect/test-a-beta-version). It should be meant for the public later and keep the guidelines (2.2) | Mobile Dive stands there for everybody and says openly that it "turns spoken instructions into taps, swipes and typing across your iPhone", with Developer Mode, pairing on the phone and a local VPN (testflight.apple.com/join/v1aUvTQM, read 2026-12-27) | Possible: one app of our kind is there. How it got through is not known, and it can be taken away |
| App Store | Only public interfaces, for what they are meant (2.5.1); a VPN only by an organization (5.4) | Nobody found who controls other apps on the phone itself. The developer of StikDebug reported being taken down (2025-12-18, his own words) | None, as Freefall works today |
| Another store in the EU | Apple notarizes it, and 2.5.1 holds there, too (marked so in the guidelines) | AltStore PAL and others exist | Small: the same rule |
| Our own website in the EU | Only for organizations that fulfil one of several conditions, such as a million installations a year (developer.apple.com/support/web-distribution-eu) | | None |

So TestFlight is the only way that has been seen to work, and it is no foundation for a product that people pay for: a build ends after 90 days and Apple may
change its mind. The page of Mobile Dive also says that somebody without Developer Mode "may need Xcode to enable it", which is question (a) above and still open.

What a try needs, in this order: an app that does not break where nothing of the Mac is there; a page on privacy and a consent of its own before a page of the screen goes to
whoever thinks (5.1.2 names AI of others); a privacy manifest; what the tunnel is for, written as it is; the undeclared option of the island and other
private calls taken out of that build. Nothing is hidden from the review. The try itself costs the membership that is there already and some days.

## For others

- **English.** Some 2,200 texts in the app and the service are Turkish, the parser (`ios/Reflex`) understands Turkish only, and names of buttons are known in Turkish,
  English and Finnish. Three parts: what the app shows and says; what the phone understands by itself; words that decide about consent, which need cases of their own.
- **Setup.** One page for each step, each with the way out when it fails. Failures of the way in name their step since #78.
- **Phones.** iOS 27 or later, because the app is built for 27.0. Only an iPhone 17 Pro Max was ever tried by us, Mobile Dive names an iPhone 18 Pro and a 17 Pro. A list
  comes from trying, with three numbers for each: the way in, a page read, the memory.
- **App Store.** Not to be expected: the app uses interfaces for developers. This is an inference, nobody was found who tried.
- **Safety.** What is right for one owner is not enough for strangers: a look from outside at consent, the locked phone and what is sent to whom, before anybody else installs it.
- **The name.** Another voice agent with the same name has far more than 40,000 stars. Before it is offered to others it needs a name of its own.
