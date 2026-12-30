# Task: a long text is read to its end, and a long request may take its time

Branch: `claude/long-texts`

## Why

On the browser phone (`mac/tests/arena.rs`, #284) the real model has done hard tasks for the first time: an exam of 40 questions on ten pages (40 of 40, 48 thoughts, 117 s), a purchase under five conditions among 88 products (right, 28 thoughts, 79 s), a novel of 25,000 words read and summed up (51 thoughts, 79 s). Two things stand in the way of more:

1. **What is longer than 600 letters loses its end, silently.** `read down` shows only the first 600 letters of each text (`SHOWN` in `mac/src/core/screen.rs`, used by `lines` and `came` through `line`). The novel has no paragraph that long. A contract has: of `benchmark/arena/content/contract.json` 74 of 80 paragraphs are longer, and 17,300 of its 65,200 letters, more than a
   quarter, are never seen by whoever thinks, so that he answers from what is left. The same happens to every article, mail and pull request the owner has summed up. `look` cuts at 90 as soon as the long texts of a page add up to more than 6,000 (`MOST_SHOWN`), and there is no line with which the model could ask for the rest.
2. **A request ends after 80 thoughts** (`MOST_CALLS` in `mac/src/agent.rs`), whatever it has achieved. The easy exam took 48. One with a page for each question, or a purchase of five things, ends in the middle.

## What to build

1. `read down` and `read up` give every text whole. `LONGEST_TEXT` (4,000) is a limit of its own for what is kept: look what it is for (texts to be found again word by word, memory of an app on the phone) and whether it has to grow for reading, or reading takes its text from somewhere else. A text that is cut all the same says how much is missing instead of "…", so that nobody takes the part for the whole.
   `MOST_READ` (12,000 letters at once, `mac/src/agent/travel.rs`): "or it would read for seconds". Whole texts fill it sooner, and a book then needs more thoughts. Reckon with `arena.rs` or the scripted minds how many reads the novel and the contract take at 12,000, 24,000 and 40,000 letters, and choose; the models of today read 10,000 tokens in well under a second. What is
   sent again with every thought costs money, too: say what your choice does to that.
2. `look` stays short, because it is asked for often. But whoever sees in it that a text is cut has to be able to get the rest: with the line that is there already (`read down`), and the instructions of the model say so in half a sentence, in the place where reading is explained (`core/prompt.rs`). No new line.
3. Instead of 80 thoughts, whatever happens: a request goes on as long as it gets somewhere. `MOST_IN_VAIN` (12 looks without a page not seen before) is there for that. Read why the fixed limit was put there ("a page that moves by itself is always a new one") and find the smallest rule that ends such a page and lets an exam of 100 questions go on: something was pressed, written or read that had not
   been before. A last limit stays, far away (400), and `LAST_LOOK` before it as now. For whoever thinks with a key and pays for it, see `brain/purse.rs`: what ends a request there stays as it is.

Both languages of the prompt (`EXAMPLES`), and the pinned sum of the Turkish prompt in `mac/tests/language.rs` changes with a word why.

## Proof

- First the tests that fail today: a page with paragraphs of 1,000 letters read with `read down` shows the last sentence of each; the same through the browser phone (`mac/tests/browser_phone.rs`), with a word at the end of a long paragraph that has to be typed. A request of 120 steps over 40 pages is done; a page that changes by itself forever ends.
- All of `mac/tests` and `engine/`, clippy, both also with `--features direct`. Time and letters of the reading on the simulated phone before and after (`mac/tests/reading.rs`).
- The lead runs the contract, the exams and the novel with the real model. Say what you expect to change.
