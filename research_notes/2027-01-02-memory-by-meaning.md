# What he told is found again in other words (2027-01-02)

The owner asked how good the memory is, and whether it knows how much of it to use, where and when. It learned what it should (69 of 69 in `mac/tests/memory.rs`) and used what it was given. But it found a fact
only by the words that it has in common with the request: told that he takes his coffee without milk, it did not think of that at "bana bir americano sipariş et".

## How much is found

Forty pairs of what he tells once and what he asks for weeks later in other words (`LATER` in `mac/tests/memory.rs`), twenty by whoever built this and twenty by somebody else, written down before. All of it is
invented. The real keeper learns the forty, and then only the choice is looked at (`what_is_remembered_is_found_in_other_words`).

| By | The builder's twenty | The other twenty | Told where nothing has to be known |
|---|---|---|---|
| its own words, as before | 6 | 2 | not counted |
| and up to twelve search words, as first built | 18, 18, 19 | 14, 14 | 0.6 to 0.9 |
| and with the instruction and the rule of today | 19, 19, 18 | 18, 18, 17 | 0.7 to 0.9 |

- The keeper writes the search words in the answer in which it learns the fact. Told to think of different requests first and to take the word that tells from each, it finds more of them than asked for words as such.
- The rule: a word of the fact itself counts as before, a search word about half as much, and one that more than three facts answer to counts nothing. The first rule had a floor for the whole score, which grew
  with the number of search words and let "bilet" find nothing as soon as two facts had it.
- Found by nothing so far: a request that names neither the thing nor anything around it ("bugün dünyada neler olmuş" for how long the news may be), and one that nobody could place ("cumartesi için bana bir yer ayırt").
- 500 facts with twelve words each are gone through in 29 ms instead of 7, in a build for tests. Nobody waits for the keeper, which works after the conversation.

## Why not simply everything

Up to some number of facts all of them could go along with every request, and whoever thinks would choose. That was measured beside it, with 56 facts: 62 requests, the plans of the real Claude
(Sonnet 5.6, low), one run, with the search words as first built. Those of today find more, and what the plans make of them was not measured again.

| What goes along | Facts told | Shows in the first plan, of 16 where it can | The older exam | Where it has no place, of 12 |
|---|---|---|---|---|
| found by its own words | 21.8 | 2 | 15 of 15 | 0 |
| and by search words | 22.5 | 6 | 15 of 15 | 0 |
| everything | 56 | 9 | 15 of 15 | 1 |

No way was faster than another (2.2 to 2.3 s to the first line, six at once). With everything told the plans use more of it, and it also gets where nobody wants it: the quarter in which he lives and the school of his
daughter stood in questions to the internet, and somebody who asked for a kebab was looked for one without meat. So only what fits goes along, as decided on 2026-12-25 (`2026-12-25-memory.md`).

## Not tried

Finding by meaning with a model for that (Apple's `NLContextualEmbedding`, or one of our own). It would have to run in the app and on the Mac alike. Only if this here is not enough in daily use.
