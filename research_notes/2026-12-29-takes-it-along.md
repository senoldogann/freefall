# What the Mac knows comes to the phone (2026-12-29)

For the switch "Mac olmadan çalış": what he has taught the Mac must not stay behind. Everything here was read in the code or tried in tests with made-up memories; on
the phone it was not tried.

## The way

- `mac/src/serve/farewell.rs`: when he turns the switch on, and before the last word to the app (`ToApp::Leaving`), the Mac sends habits, facts and maps in pieces of 48 KB
  over the sealed line, the next one after the answer to the last. A ping of the app is answered between two pieces.
- The app passes each piece unread to `freefall_here_take_along`, and the answer back. The engine keeps them in memory; after the last one it checks the digest of the whole and
  joins it with the files in the folder of the book, under the names and in the form of `mac/src/store.rs`. A line that ends in the middle changes nothing.
- An app that cannot do it does not say `takes_along` when it greets, and the Mac leaves at once. Otherwise it leaves after 20 s at the latest, says so in the log
  (counts and bytes, nothing else), and tries again the next time it leaves. If the line ended twice in the middle of it, it leaves without: it may be the taking that ends the app.
- What he forgets or changes on the page "Hafıza" while the pieces are on their way is done first, and the sending begins anew. If he turns the switch off, the Mac stays.

## How two sides are joined (`mac/src/core/along.rs`)

- Habits: one request, one habit, with its other ways of saying it. The side that has changed it since the last time wins; if none or both have, the newer use.
- Facts: as `fact::learned` decides. What he has locked counts more than what he said, that more than what was counted, and after that the newer one. The loser is over from today.
  Then each side loses what it had made of a fact that is not believed any more, as in `Keeper::change`.
- Maps: app by app the newer one. If both have learned an app by themselves, the one that has seen more.
- Forgotten things stay forgotten, on both sides. The file `taken` on the phone keeps prints of what the Mac had the last time (HMAC, with a key made of the key of the folder).
  What was in it and is missing on one side now was forgotten there. It counts only for the same memory: the Mac keeps a random number for that in `origin`, which is lost together with
  everything else if its key is lost, so a Mac that begins anew takes nothing away.
- A file on the phone that cannot be read stays as it is, and the other kinds are taken.
- Order of writing: habits, maps, facts, `taken`. A stop after any of them, and the next try, lead to the same end as one try without a stop (tested for each).

## What does not go along

- Plans. The app has kept the list since the last Mac (`LastSeen`), to be looked at. What lies in `plans.sealed` would be carried out by whoever reads it, on the phone and on the Mac.
- The diary of which app he used when (`usage`). `Keeper::recount` with an empty diary would delete all facts that were counted, so nobody may call it on the phone.
- What was said in the last three minutes and not looked through yet. The Mac learns it after it has left, and it comes the next time.
- The ways of long requests (`ways`): the store is not on this branch. It has the form of the habits; on the merge it becomes one more kind in `Package` and `take_in`.

## Back to the Mac (not built)

What the phone learns alone stays on the phone. For the way back:
- the same package from the phone, made by the engine, asked for by the Mac when it is wanted again, before it takes the first request;
- the same join on the Mac, with prints of what the phone had, kept beside the Mac's files. The rules are the same from both sides (each is tested in both directions);
- the Mac has its stores open while it runs, so the join has to go through `Habits`, `Facts` and `Maps` in memory and not through the files;
- an order for both ways when he turns the switch off and on within seconds: one exchange at a time, and the one that was begun ends first.
