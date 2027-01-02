# Chats, and several agents at once

The owner's wish of 2027-01-02, and his yes to this design the same morning. Example that he has seen: a moving page with five scenes; his references: four
screens of T3 Code's iPhone app (chat, "+" menu, choice of the model, list with groups).

## Why

1. A question of the agent takes only yes or no. On a card that says what he has to do himself he wants to say something else: "leave that out and go on".
2. Whoever says something new while a request is under way ends it. He wants to go on with the next thing, and come back to each of them.
3. He sees one line of what is done. He wants to follow it as it happens, and it has to feel as fast as it is.

## What he sees

**Chats**, the first page. What is under way stands above, each with a sign for what it is at: uses the phone, looks on the internet, waits for the phone, waits for
him (amber, and so in the island). Groups of his own with a name, a sign and a colour, folded and unfolded, their chats on a line below. What is over by day, older
ones behind one row. Below a bar with chats, plans, memory and settings, and a round key for a new chat.

**A chat.** His words in a bubble, what the agent tells as plain text that appears as it is written, steps as quiet rows that fold into one ("opened 2 apps, read 3
pages"), pictures that the agent has taken side by side. Below the field: "+" opens photo library, camera, files and the vault; a chip says who thinks and opens the
choice; while full trust is on a chip says until when and ends it; microphone; one round key that sends, or stops as long as nothing is written. Above it, while
something is asked, the card with its two keys: the field below answers it in words. What was asked stays in the chat as a row with what he answered.

**A new chat** is empty but for the stage of the look he wears, which is the talk button, and "Ne yapayım?".

**Who thinks** is a sheet: on the left everybody he has a key for, then the models with a star for favourites, below how much to think, how much to ask, and whether
the Mac is wanted.

Colours, letters, signs and corners come from the look, as everywhere. Sizes, distances and motion come from T3 Code (MIT, credit in `NOTICE.md`; neither its name
nor its logo).

## Rules

- **Words are never a yes.** Paying, sending, deleting and whatever else asks goes ahead only with the key, or his face for the vault. An answer in words counts as
  "not this press", and the agent hears the words. For the rest of that request such a step needs the key even where whoever judges would let it pass as asked for.
  A plain "evet" the app answers itself: the card stays and says which key to press.
- **What he says while something is asked is the answer to it:** in the chat whose key he has pressed, and wherever else he calls from in the one that asks. What the phone does by
  itself ("saat kaç") gets a chat of its own there.
- What he writes into a request that is under way reaches the agent with its next look, and ends nothing. What came too late for that is asked for anew below the answer. A
  new chat begins a new request.
- At most three at once. One of them has the screen, because iOS shows one app; the others think, search the internet or use what our app does without the screen.
  Whoever has the screen keeps it until he is done or rests, and hands it on earlier only where he opens another app anyway: no page is lost there. A question keeps it while it stands there,
  and a payment, a code or his face for three minutes, as today (`HOLD`).
- Helpers find out. They read, search and leave notes for each other; only the agent of the chat pays, sends, deletes and plans, with the same questions as ever.
- Every chat has its own context: what was said and told in it, and nothing of another.
- Chats stay on this phone, sealed with a key from its Keychain, in no backup. What was read off the screen is in there, too; he has agreed to that. What he deletes is
  gone from the disk. The newest 200 stay, pictures in the newest 30.
- What he says behind other apps goes on with the last chat for five minutes, and begins a new one after that.

## Ways that were weighed

- *T3 Code's own screens in our app.* They are TypeScript on React Native with their own state; it would bring a second engine into the app and lose the looks. Dropped.
- *A chat beside the page of today.* Two ways to the same thing. Dropped: the chat takes the place of the page.
- *Chosen:* pages of our own in `ios/Looks`, with the measures of T3 Code.
- *Several agents on one screen in turns of a second.* An app takes up to a second to come back, and a thought takes as long. Dropped: whoever has the screen keeps it
  until he waits or is done.
- *A browser of its own for every helper.* iOS is said to stop web pages of an app behind others. To be tried on the phone before anybody builds on it.

## How it is made

The order is that of the pull requests. Each is finished by itself.

1. **Words and what is being written** (Rust). `FromApp::Consent` takes `words`; `FromApp::Say {id, text}` for a request under way; `FromApp::Task` takes `chat` and
   `before`; `ToApp::Writing {text}` with all that is written of an answer so far, at most twelve times a second; `ToApp::Missed` when a step did not fit;
   `ToApp::Picture {jpeg_b64}`. All optional for older ends. *Proof:* a card answered in words goes on with them in tests of service and app; the consent exam with the
   real model has no step taken for words; the first words of an answer are in the app before its last line.
2. **The pages** (`ios/Looks/Sources/Looks/Chats`). *Proof:* pictures of every state in two looks, light and dark, at the usual and the largest letters.
3. **Chats in the app** (`ios/App`). *Proof:* in a simulator a recorded answer of 2,500 letters runs in without a frame over 16.7 ms that the page is to blame for, 200
   entries scroll without a hitch, and a chat is there again after the app was ended.
4. **Three at once** (engine, service, app). *Proof:* the tests of jobs with faults in every moment for two requests side by side; on the phone one that reads and one that
   searches end sooner together than one after the other.
5. **Helpers** that leave notes and hand over. *Proof:* three places compared by three helpers, one appointment written by the agent of the chat.

Left to whoever builds: names inside, which rows fold when, how a group is edited.
