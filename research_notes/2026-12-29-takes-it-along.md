# What the Mac knows comes to the phone (2026-12-29)

For the switch "Mac olmadan çalış": what he has taught the Mac must not stay behind. Everything here was read in the code or tried in tests with made-up memories; on
the phone it was not tried.

## The way

- `mac/src/serve/farewell.rs`: when he turns the switch on, and before the last word to the app (`ToApp::Leaving`), the Mac sends habits, facts, the ways of long requests and maps in pieces of 16 KB
  over the sealed line, the next one after the answer to the last. A ping of the app is answered between two pieces.
- The app passes each piece unread to `freefall_here_learned`, and the answer back. The engine keeps them in memory; after the last one it checks the digest of the whole and
  joins it with the files in the folder of the book, under the names and in the form of `mac/src/store.rs`. A line that ends in the middle changes nothing.
- An app that cannot do it does not say `takes_along` when it greets, and the Mac leaves at once. Otherwise it leaves after 20 s at the latest, says so in the log
  (counts and bytes, nothing else), and tries again the next time it leaves. If the line ended twice in the middle of it, it leaves without: it may be the taking that ends the app.
- What he forgets or changes on the page "Hafıza" while the pieces are on their way, or while the Mac was still at work, is done first, and the sending begins anew. If he turns the switch off, the Mac stays.
- If it did not come along, or not all of it, the last word of the Mac says so (`is_left_behind`), and one line under the switch tells him to turn it off and on again.

## What is forgotten on the Mac goes from the phone

- Whatever he forgets on the Mac while something of it may lie on the phone, the phone is told to let go of all that came along (`ToApp::LetGo`), and after "forget everything" of all that it has. It
  does not hear what it was. The Mac keeps in the file `handed` that this is owed, written before anything is forgotten: until the phone has answered it is told again on every new line, also after
  a restart. Before a taking the Mac waits for that answer.
- Letting go is not forgetting. The prints of what goes are taken out of `taken`, so all that the Mac still has comes again with the next taking. The prints of what he had forgotten on the phone
  before stay, so that does not come. What the phone has learned by itself stays. What stays is noted before the first file is written, so that a stop in the middle is ended by the next
  letting go or the next taking, and not read as his wish.
- A lock that he has set or taken off on the phone, on a fact that came along, is lost with a letting go: the Mac's comes again. No page on the phone can do that yet.
- A Mac that begins anew has the phone let go of what it gave itself, and not of what the one before gave: nobody could bring that again.

## How two sides are joined (`mac/src/core/along.rs`)

- Habits: one request, one habit, with its other ways of saying it. The side that has changed it since the last time wins; if none or both have, the newer use. If both do the same, all other ways of saying it stay.
- Facts: as `fact::learned` decides. What he has locked counts more than what he said, that more than what was counted, and after that the newer one. The loser is over from today.
  A lock that he has taken off on one side is off. Then each side loses what it had made of a fact that is not believed any more, as in `Keeper::change`.
- Maps: app by app the one that was changed since the last time, or else the newer one. If both have learned an app by themselves, the one that has seen more.
- Forgotten things stay forgotten, on both sides. The file `taken` on the phone keeps prints of what the Mac had the last time (HMAC, with a key made of the key of the folder).
  What was in it and is missing on one side now was forgotten there. It counts only for the same memory: the Mac keeps a random number for that in `origin`, which is lost together with
  everything else if its key is lost, so a Mac that begins anew takes nothing away.
- A file on the phone that cannot be read stays as it is, and the other kinds are taken.
- Order of writing: first into `taken` what is about to be written, then habits, ways, maps, facts, and after each of them that this kind was taken. The next try after a stop at any of them
  leads to the same end as one try without a stop, also if he has forgotten something meanwhile. Tested for each, and with made-up stories of 28 days (8 in the tests, once 300; `STORIES=300`) in which
  both sides learn and forget by chance, the phone lets go now and then, and the disk refuses now and then.

## What does not go along

- Plans. The app has kept the list since the last Mac (`LastSeen`), to be looked at. What lies in `plans.sealed` would be carried out by whoever reads it, on the phone and on the Mac.
- The diary of which app he used when (`usage`). `Keeper::recount` with an empty diary would delete all facts that were counted, so nobody may call it on the phone.
- What was said in the last three minutes and not looked through yet. The Mac learns it after it has left, and it comes the next time.

## Open

- The page still says that the memory waits on the Mac. It lies on the phone now, but nothing there uses it before task 60.
- The order of the farewell in `serve/farewell.rs` (first the answer to a letting go, then the pieces) was read and not tested: a `Service` cannot be made without the Keychain.
- For whoever lets a request on the phone learn (task 60): these files are written under the lock of the book. A request that has read them before has to read them again before it
  writes, or it puts the old ones back.

## Read by others

Three read it to break it, three others tried to refute them: 14 of 17 claims held and are mended, each with a test that failed before where one was possible. The largest: a habit that both
sides have was lost when a counted fact went away, and other ways of saying a habit that were found after the first taking never came.

## Back to the Mac (not built)

What the phone learns alone stays on the phone. For the way back:
- the same package from the phone, made by the engine, asked for by the Mac when it is wanted again, before it takes the first request;
- the same join on the Mac, with prints of what the phone had, kept beside the Mac's files. The rules are the same from both sides (each is tested in both directions);
- the Mac has its stores open while it runs, so the join has to go through `Habits`, `Facts` and `Maps` in memory and not through the files;
- an order for both ways when he turns the switch off and on within seconds: one exchange at a time, and the one that was begun ends first.
