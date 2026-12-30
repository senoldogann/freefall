# Task: a document without text is read in one go

Branch: `claude/pictures-in-a-row`

## Why

Some pages have no text that iOS could tell: a scanned document, a book in a reader that draws its pages, a chart, a long picture. The agent reads them one screen at a time: `scroll down`, `picture`, a thought, again and again. Measured in the owner's own use on 2026-12-30: a page of three elements, 16 thoughts, 43.5 s. Of that a
scroll took about 0.5 s, a picture 0.4 s and a thought 1 to 2 s, so nine tenths of the thoughts only said "go on".

Wanted: one line reads all of it, and whoever thinks gets the pictures together.

## What to build

1. `read down N` on a page that has next to no text of its own takes a picture of each screen on its way instead of its texts, and all of them come with the next message, in order, the screen it began on first. Decide by what the list has: a page with a heading, a button and nothing else is such a page, a page with paragraphs is not, and a page with
   both (a text with charts) stays as it is. `picture` alone stays as it is, too.
2. It ends at N, at eight pictures, or where the page ends. The log of that request says `end_of_page` for scrolls after which more came: on a page that is only a picture the elements do not change, so iOS's answer and the list say nothing about whether it moved. Compare the small pictures themselves.
3. `Mind::ask` (`mac/src/ports.rs`) takes one picture today. It takes several: Claude Code (`brain/claude.rs`), the direct way (`brain/direct.rs`) and all others (`brain/chat.rs`), each as its documentation wants it. Look up how large a picture each may be and how many, and what they cost; say in the pull request what eight of them cost with Sonnet. What is said of a
   model that cannot see (`chat.rs`) holds for several as for one. Pictures of earlier messages are sent again with every thought by some of them: see how `chat.rs` leaves them out, and that eight do not make each following thought slow.
4. A page with a secret field, or on which a number was hidden, is not looked at (`NO_PICTURE`, `NO_PICTURE_OF_NUMBER` in `mac/src/agent.rs`). That holds for every screen on the way, not only for the first: such a one is left out, and it is said that it was.
5. Memory: in the app all of this runs beside a tunnel that may take 50 MB (`mac/src/picture.rs`). One picture after another is made small, and never two large ones are held.
6. The instructions of the model (`core/prompt.rs`, both languages, and the pinned sum of the Turkish prompt with a word why): in half a sentence where `read down` is explained. With an app from before this everything goes on as it does today.

## Proof

- First the tests that fail today. With the browser phone (`mac/tests/browser_phone.rs`) and a scripted mind: a page that shows six screens of text drawn into pictures, whose last word has to be typed; how many thoughts and how many pictures before and after.
- A page that is a picture of one screen ends after one. A page whose third screen has a field for a password gives the others and says that one is missing.
- `cargo clippy --all-targets -- -D warnings`, `cargo test`, both also with `--features direct`, and `engine/`.
- The lead tries it with the real model and on the phone. Say what you expect: thoughts, seconds, tokens.
