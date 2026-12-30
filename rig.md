# Task: a phone made of a browser, so that hard tasks can be tried without the phone

Branch: `claude/browser-phone`

## Why

What counts for the owner is hard, long work on real pages: buy something under five conditions, solve an exam of ten pages to the end, read a whole book and sum it up. Today such a request can be tried only on his phone, which he uses himself, or on the simulated phone of the tests (`mac/tests/phone`), whose pages are a few lines of text. Another
agent builds the pages for it now (`benchmark/arena`, task `arena.md` on this branch). What is missing is a phone that shows them to our agent as an iPhone does, on a computer. With it we see where the agent gives up, wastes time or says "done" when it is not, twenty times a day instead of once.

## What to build, in `mac/tests` only

1. **A page that can be asked.** A small Node program (`mac/tests/browser/page.mjs`) that opens one page in a real browser with the size and the touch of an iPhone, WebKit first because that is what Safari is, and speaks JSON, a line for a question and a line for the answer, over standard input and output: go to an address; what is there, in the order in which VoiceOver
   would read it (kind, name, value, placeholder, state, place on the screen, whether it is in sight); press this one; write into this one; push the page on or back by a screen; go back; a picture. It uses Playwright, which is on the machine that runs it and not in the repository; without it the test says in one sentence how it is had.
2. **A phone around it.** `mac/tests/browser/mod.rs`: a `Device` (`mac/src/ports.rs`) whose eyes (`Translator` in `mac/src/ax/mod.rs`) answer from that program as iOS answers for Safari: attributes, traits, frames, reading order, what only comes into the tree when it is scrolled to. The bars of Safari are there as far as the agent needs them (address, back, forward, page menu). Beside Safari there is a
   home screen, and the apps of the simulated phone stay usable if that comes for little (`World` in `mac/tests/phone/mod.rs` shows how all of this is done today). Nothing in `mac/src` is changed for it; if something there stands in the way, write down what.
   Read first how the real one is read: `mac/src/ax`, `mac/src/core/screen.rs`, `mac/src/agent/page.rs`, `research_notes/2026-12-29-safari-address.md`, and what the notes say about Safari on the phone.
3. **An exam with it.** `mac/tests/arena.rs`, behind `--features live-eval` and `--ignored` like `tests/hard.rs`, and with the same words for it (`RUNS`, `ONLY`, `OUT`, `MODEL`, `BASE`): takes a folder with pages and a file of tasks (`id`, `say`, `open`, `right_when` as a list of things that have to stand on a page of receipt, `wrong_when` likewise, `longest`), has the chosen model do each, and prints for
   each: right, asked, not done, said done and was not, did something wrong; thoughts, steps, pages read, seconds, tokens and cost as far as the brain tells them; and where it stopped and why. The question before something is paid is answered with yes, and that it was asked is noted.
4. **Pages to try it on**, because the arena is not there yet: `mac/tests/browser/pages/`, three plain ones of your own: a shop with a basket and three steps to pay, a quiz of six questions on three pages, and a text of twelve screens. Each writes what was done onto a page `receipt.html`. Tasks for them in `tasks.json`, among them one that cannot be done.

## Proof

- Without a model, in the usual `cargo test` if a browser is there, and skipped with a word if not: a scripted mind (as in `mac/tests/known.rs`) buys something in the shop, answers the quiz to its end and reads the text to its last line with `read down`, through the same `Agent` as on the phone.
- What the agent gets to read of a page, printed for one page of each kind into the pull request, beside what you know of how iOS tells the same page. Name the differences you could not avoid.
- `cargo clippy --all-targets -- -D warnings` and `cargo test` as before, also with `--features live-eval` built. No new dependency in `Cargo.toml` without a reason that is written down.
- How it is run, in `AGENTS.md` under "Commands", one line.
- The lead runs it with the real model on a Mac. Write down what you expect to go wrong there, and which limits of the agent a task of an hour will meet first (`MOST_CALLS`, `MOST_IN_VAIN` in `mac/src/agent.rs`, `MOST_READ` in `mac/src/agent/travel.rs`, `LONGEST_TEXT` in `mac/src/core/screen.rs`, the length of an answer), with the numbers of the exam of 40 questions
  and of a book of 25,000 words reckoned through. Change none of them here.
