# Task: in English, too, what was done once is done again without a model

Branch: `claude/english-habits`

## Why

In Turkish the agent knows two kinds of requests without asking a model: what an ability does at once ("bütün uygulamaları kapat", `Saying` in `mac/src/abilities`) and what was done before, also with another name in it (`mac/src/core/habit.rs`).
In English every request is thought about and nothing is learned:

- `mac/src/here.rs`, `known_with`: "all of it goes by Turkish endings, so in English every request is thought about"
- `mac/src/serve/known.rs:93` and `engine/src/lib.rs:840`: only a request in Turkish leaves something to learn

The same agent runs in the service on the Mac and inside the app (`engine/`), so both get it from one change.

## What to build, in two commits that stand by themselves

1. **What the phone does at once.** Every `Saying` of the abilities, the opening of an app and the pages of the settings also in English, in the words people use ("open Spotify", "close all apps", "close everything except Spotify", "turn on airplane mode", "turn the flashlight off", "dark mode on",
   "take a screenshot", "make the text bigger", "open battery settings", "stop notifications from Instagram"). The two languages stand beside each other in the same place, as `Both` and `say!` do it, so that nobody changes one and forgets the other. An English phone knows the English ones, a
   Turkish phone the Turkish ones: nothing a Turkish phone understands today may change.
2. **What was done before.** A learned way is known again in the same words and with another name in the place of the name ("open the Duolingo page in the App Store", later "open the Spotify page in the App Store"). English has no endings on names; what tells the parts apart are the
   words around them ("in", "on", "to", "for", "from", "that", "saying"). Read `habit.rs` completely before you decide how: its checks (a star that swallowed a second request, a name that is described and not named, a word that turns the request around) protect the owner from the wrong thing being
   done, and each of them needs its English counterpart or the reason why there is none. The teacher (`mac/src/teacher.rs`) gets its examples in English through `core/prompt.rs`, as the other prompts do. Rephrasing (`core/rephrase.rs`) stays off in English for now: exact words and other
   names only.

What was learned in one language is not asked in the other: a phone that changes its language must not run a Turkish pattern against an English sentence by chance. The files that keep the habits stay readable for the version before.

The rule is the old one: a wrong thing done is worse than a thought too many. What is not certain is left to the model.

## Proof

- Turkish does not move: all tests that are there, unchanged, and `mac/tests/known.rs`, `habit_context.rs`, `abilities.rs` above all. Where a test has to change, say why.
- English: a table of sentences in `mac/tests/abilities.rs` in the way of the Turkish one, those that are to be known and those that only sound like it ("open the door", "how do I close all apps", "don't turn on airplane mode", "remind me to turn off the light", "open the second one", "close it"). At least 80 and 60.
- For learning: patterns learned from one sentence and asked with ten others, right ones and traps; nothing is learned from a request that failed, as in Turkish. The real model is not asked in your tests; the lead runs `tests/teacher.rs` with it.
- `cd mac && cargo clippy --all-targets -- -D warnings && cargo test`, the same with `--features direct`, `cd engine && cargo test`. On Linux one test of `remote.rs` (`a_line_that_was_reset_does_not_keep_the_other_one_knocking`) is known to fail; nothing else may.

## Where things stand (2026-12-30, 20:40)

Nobody has written any of this yet: whoever had it before lost the work. `main` has moved a lot today; begin from its newest commit. Push after each of the two commits, so that nothing is lost if your machine ends, and open the draft pull request after the first.
