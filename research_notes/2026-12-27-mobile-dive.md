# Mobile Dive compared with Freefall (2026-12-27)

skydiveios.com, source at github.com/PallavAg/mobile-dive. Read, not run. Six readers, each checked by a second one; what the second one did not
confirm is left out or called a guess. Paths of theirs start at their repository.

## What it is

An iPhone app that opens the phone's own RemotePairing way, looks at pictures of the screen and lets a model from the internet (or a small one on the
phone) decide one touch after the other. English. A session begins with a call and ends with it. Public since 2026-12-18.

## Where Freefall is behind, in the order in which it is worth something here

1. **A stop did not stop a step that waits for the second opinion.** Found while comparing (theirs checks before every gesture,
   `RouterCall.swift:872-886`). Mended the same day, `mac/tests/stop.rs`: before, the message was sent after the stop.
2. **The yes on the lock screen does not ask for an unlocked phone** (`ios/Shared/Intents.swift`, `ConsentIntent` has no `authenticationPolicy`; theirs has
   `.authenticationRequired`, `SessionNotices.swift:143`). Apple's pages disagree about what iOS does then, so it is tried on the locked phone. In a job a yes
   even lets the Mac unlock the phone.
3. **A pairing that iOS forgot is never renewed**, not even at home by `freefall install` (`mac/src/setup.rs:48`), and the app is sent the same dead record for ever.
   Theirs and StikDebug say that a new passcode is enough for that. The library tells this case apart (`PairVerifyFailed`). Needed before F8.
4. **The Mac calls port 49152 only** (`mac/src/remote.rs:33`). They saw 49152 on one iPhone and 58104 on another. The app's tunnel finds the right one and does
   not tell the Mac. Needed before F8. A search through all ports is not needed: in SideStore #1847 the port had not moved.
5. **A picture shows what the text hides.** A page with a password field is never photographed; a card number, an IBAN or a code that stands there as plain text
   is hidden in the list only (`mac/src/agent.rs`, `has_secret`). Theirs hides nothing at all.
6. **`touch X Y` does not look again** before it touches a place on a picture (`mac/src/agent/press.rs`). Theirs compares the spot first. How often ours is used has to be counted.
7. **Our finger flicks.** 42 % of the height in 220 ms at one speed: by our own estimate a page may roll on for more than a screen, and lines are skipped
   without a word. They measured no roll at all, ten of ten, with six last movements 32 ms apart and 50 ms of rest (`Investigations.md:353-364`). Used only
   where a page knows no "page down".
8. Text of pages can carry our own closing tags (`</screen>`); only `<before>` is cleaned.
9. The microphone has no observer for interruptions, and the island may stop changing after 30 s when only sound keeps the app awake. Both read, neither seen.

## What they can and we cannot

- Pair without any computer: the app plays the computer over Bonjour, the owner approves under Ayarlar › Gizlilik ve Güvenlik › Geliştirici Modu.
- Put Apple's developer image on the phone without Xcode (20 MB, signed by Apple's server). For us the cheaper way is the Mac: `cryptexd::install_ddi` in the library
  that is already here, over Tailscale, too.
- Both belong to "without the Mac" (line 6 of the plan). Building and signing the app needs a Mac in any case.

## Where Freefall is ahead

- The way stays open and carries the private network; theirs opens for each call, wants airplane mode for a moment on mobile data and puts Tailscale out.
- Controls are pressed by their name, not by a place on a picture. Theirs needs 1.3 to 1.8 s for every step; a known request of ours takes 0.28 s in the median.
- Turkish; habits; a memory; plans; jobs of several parts with a ledger.
- Another Claude judges what cannot be undone, and code writes the card. With theirs the model that reads the page decides whether to ask.
- A hanging screen reader costs 1.7 s; they restart the phone.

Their whole loop runs on iOS 27.3, on an iPhone 18 Pro: a good sign for F8, no proof for this phone.

## A model on the phone (12 GB)

They offer Sico-GUI-4B on the Neural Engine. Their own numbers, on a 17 Pro: 2.6 GB to download, 4.1 to 4.9 GB of memory, 10 min of setup after every update of
iOS, 0.4 to 0.8 s to choose among names, 2.4 to 7.8 s for a step from a picture, English, "gets lost in long tasks".

- It fits. It does not make Freefall faster while Claude can be reached: if every simple thought took 0.3 s, that would save 4 % of the owner's waiting in sum
  and nothing in the median (2026-12-26-decisions.md).
- In Turkish the model it is made from chose the right thing 31 of 40 times, Sonnet 40 of 40.
- It would have a use without the Mac or without the internet. Tried first then, because it needs no download: Apple's own model, which was never tried here.
- What it may never do is judge consent.
