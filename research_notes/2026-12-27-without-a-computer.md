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

## For others

- **English.** Some 2,200 texts in the app and the service are Turkish, the parser (`ios/Reflex`) understands Turkish only, and names of buttons are known in Turkish,
  English and Finnish. Three parts: what the app shows and says; what the phone understands by itself; words that decide about consent, which need cases of their own.
- **Setup.** One page for each step, each with the way out when it fails. Failures of the way in name their step since #78.
- **Phones.** iOS 27 or later, because the app is built for 27.0. Only an iPhone 17 Pro Max was ever tried by us, Mobile Dive names an iPhone 18 Pro and a 17 Pro. A list
  comes from trying, with three numbers for each: the way in, a page read, the memory.
- **App Store.** Not to be expected: the app uses interfaces for developers. This is an inference, nobody was found who tried.
- **Safety.** What is right for one owner is not enough for strangers: a look from outside at consent, the locked phone and what is sent to whom, before anybody else installs it.
- **The name.** Another voice agent with the same name has far more than 40,000 stars. Before it is offered to others it needs a name of its own.
