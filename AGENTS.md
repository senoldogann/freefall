# Freefall

A voice agent for one iPhone. `ios/` is the app (SwiftUI, Swift 6), `mac/` the service that reaches the phone and thinks with
Claude (Rust), `ios/Reflex/` the parser that understands plain Turkish requests without a model, `voice/` the voice that speaks on the
phone.

## Before anything else

`PLAN.md` is loaded with this file. Take the next task from it, follow its rules, and mark a task done only after its proof
passed on the phone.

- Never say or write that something is certain because you know it. Look it up in documentation, source code and what
  developers report, or try it on the phone; name the source or the measurement.
- Speed and the right action are the goal of every change. Measure both before and after.

## Commands

- First time on a Mac: `tools/local.env` with `FREEFALL_PHONE=<UDID>` and `FREEFALL_TEAM=<team id>`.
- Mac: `tools/build-mac.sh` builds and signs; `cd mac && cargo test`, `cargo clippy --all-targets`.
- App: `tools/build-app.sh` builds and installs a debug build; `cd ios/Reflex && swift test`.
- Voices: `tools/voice.sh` makes them small and puts them on the phone; needed again when the app was deleted. Engine in
  `voice/` (Rust, its own crate), tried on the Mac with its `try` program.
- Service: `freefall install --phone <UDID>` replaces and starts it, log in `~/Library/Logs/Freefall.log`.
- Try sentences on the phone: `tools/tour.sh "..."`. Try single steps without Claude: `tools/script.sh < lines`.
- Apple's documentation as text: `python3 -I tools/appledoc.py alarmkit/alarmmanager`.

## What is easy to get wrong

- One program talks to the phone at a time. A second connection ends the first one's heartbeat, so the tools stop the service
  and start it again when they are done.
- The library does not check who answers at the phone's end of RemotePairing, so it is used only at addresses Tailscale vouches
  for (`mac/src/remote.rs`).
- Build output lives in `~/Library/Caches/freefall`, never in the project.
- An unsigned rebuild loses the Keychain items and the local network permission of the service.
- Plans, habits, facts and usage are sealed with a key from the Keychain. If it is refused, sign the program; a new key in its
  place would cost the owner everything that is remembered.
- Never start `claude` with settings or hooks switched off.
- Never scan accessibility attributes blindly: it crashes SpringBoard and wedges `axauditd`.
- Tests at night: `freefall rehearse silent` mutes test builds and writes what would have been heard to a file; `aloud` ends it.
- What the owner says, reads or writes never goes into a log. `FREEFALL_TRACE=1` is for tests only.
- The passcode is only in the Keychain. It is typed once; after a refusal it is not tried again.
