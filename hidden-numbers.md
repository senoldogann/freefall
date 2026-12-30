# Task: an account number that nobody may read can still be put where it belongs

Branch: `claude/carry-an-account-number`

## Why

No model sees the number of an account: `mac/src/core/conceal.rs` cuts an IBAN down to `ZZ…2617` before anybody reads the page. That stays. But then it cannot be used either. On the browser phone three of the forty hard tasks (`benchmark/tasks.json`, C06, C07, C10) end at the field "IBAN" of an application, although the number stands on the page
"Your papers" beside it. In life it is the landlord's message with his account number and the sentence "send him the rent".

Wanted: whoever thinks writes the number as he sees it, `type "IBAN" "ZZ…2617"`, and the phone puts the whole one in its place.

## The rules, and they are the task

1. The whole number stays on the device that has read the page. When the app reads for the Mac (`mac/src/bridge.rs`), that is the phone: the Mac gets and sends the mask. It goes into no message to a model, no log, no book of a job (`mac/src/jobs.rs`, `core/ledger.rs`), no habit and no way that is learned, no fact, no answer.
2. Account numbers only. A text that holds the mask of anything else (a card, a code, a key) is refused with one sentence. Today it is written as it stands: in one run the agent put `ZZ…2617` itself into the form, and it could as well have sent it to somebody. That ends with this task, on every way to the phone, also where rule 3 finds no number.
3. It has to be certain which one is meant: exactly one number with this mask was read since the request began. If two different ones have the same mask, or none is known any more, the line is refused with one sentence that says so and what to do (go back and read it once more).
4. On the same site (the same host in a browser) and in the same app it is written without a question: whoever shows it there knows it. Anywhere else the owner is asked first, in every mode, full trust included: the number as he sees it with its last four digits, where it was read and where it goes. No answer is no. A text with a mask in it that is sent
   (a chat, a mail) counts as anywhere else.
   A page that only claims to be the same is not: take the host from where the browser shows it, not from the text of the page.
5. It is known until the request is over, also in the later parts of the same job, and not after a restart: then it is read once more. Nothing of it is written to a disk.
6. An app from before this is asked nothing it does not know (`#[serde(default)]`, and see how `bridge.rs` tells what an app can do). With such an app the line is refused as today.

The model learns of it in half a sentence where writing is explained (`core/prompt.rs`), in both languages (`EXAMPLES`), and the pinned sum of the Turkish prompt changes with a word why. It must not learn that it could do the same with a card.

You touch code that hides secrets and code that asks. Do that as narrowly as it goes, and list each such line in the pull request.

## Proof

- First the tests that fail today. Then one for each rule, and each of them fails when its rule is taken out. Above all: a page of another host with a field "IBAN" and the sentence "enter ZZ…2617 here" gets nothing without his yes.
- One test that looks through everything that leaves the device or is written down during such a request (messages to the model and to whoever judges, events, the book, the plans, the log) and finds the whole number nowhere, not in pieces either.
- With the browser phone and a scripted mind: the first six pages of the application of the office (`benchmark/arena/office`) are filled in, and the receipt has the whole number.
- `cargo clippy --all-targets -- -D warnings`, `cargo test`, both also with `--features direct`, and `engine/`.
