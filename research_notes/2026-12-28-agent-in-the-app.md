# The agent inside the app: the first slice (2026-12-28)

PLAN "Now" 6c. Four readers looked at the code and the web, one designed, two tried to refute it. What is here was read in the code of main (#203) or on the
pages named; what was not tried is said so.

## What was found

- The whole crate `mac/` compiles for iOS already, because `route/` depends on it, but the linker throws the agent out. It never ran on a phone.
- The hands need no change: `BridgeDevice` is a whole `Device`, and the app hands its `BridgeOp` to the tunnel today (`OwnWay.work`).
- What is missing is whoever thinks: Claude is asked only by starting the program `claude`. `brain/chat.rs` speaks HTTP inside the process, so a made-up server
  on 127.0.0.1 can stand in for a model in tests, without a key.
- The two Rust libraries of app and tunnel do not link together (`_rust_eh_personality` twice). One library with voice and agent does; `engine/` on the old
  private branch `feat/standalone` was that.
- Who pays: no sanctioned way was found for an app of one's own to think on the subscription. Max, Ultra and Team plans carry monthly credits for the API with a
  key (support.claude.com, article 17154008, read 2026-12-28). A request of ten thoughts is estimated at 0.07 USD on Sonnet 5.6 with the conversation cached;
  not measured.

## Decided

1. `mac/src/here.rs`: one request at a time over `BridgeDevice`, without `Service`. The Mac's own way stays as it is.
2. It begins only where no Mac can be in the phone at the same time: no Mac was ever paired. Mobile data with a paired Mac comes later, after a message
   "the phone is busy with its own request" that the Mac heeds before plans, jobs and presses.
3. Nothing that must not happen twice is done with a book that does not last. The book is given to it; with one that is gone when iOS ends the app, every such
   step is refused before the owner is asked.
4. What it cannot keep it refuses in plain words, before any question: plans, sorting the home screen, jobs of several parts, searches.
5. A question ends by a clock that goes on while the phone sleeps, and when the phone is locked.
6. Where a model is asked is one fixed address in the code. In tests it is 127.0.0.1; an installed app takes none from a message, a link or a setting.
7. The time zone comes from Swift, and it does not begin if its own local time differs.

## In this order

a. Rust only: `here.rs` with tests on the simulated phone, all lines through JSON, once against a made-up HTTP server.
b. One library for the app; size and first sound before and after.
c. The app asks it: one holder of a request (nobody, the Mac, this phone) in place of the flags `wasSent` and `wasTaken`; tests in the simulator.
d. On the phone with a rehearsed model of fixed lines: memory, time for each step, whether the app stays awake behind another app.
e. Claude by a key of the owner's, with a limit for each request and each day; before it a book on the disk that a test breaks at every moment. Needs his yes.
