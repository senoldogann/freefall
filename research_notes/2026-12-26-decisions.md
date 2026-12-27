# Would another decision maker make it faster? (2026-12-26)

The owner asked for a decision model such as Jev, on the phone if possible, to shorten the thinking. Everything below was measured on this
Mac or the owner's phone on 2026-12-26 unless a source is named.

## Where the time goes

The log of 2026-12-25 and 26, 87 requests with every step written down, 521 s: 47 % steps on the phone, 29 % waiting for the first line of
the model, 16 % looking things up on the internet, 8 % the rest. Upper bounds for all of them together, and for the median of those that think
(8.0 s):

| Lever | Sum | Median |
|---|---|---|
| every request that thinks were a habit | -34 % | -43 % |
| half of them | -17 % | -24 % |
| every thought took 0.3 s | -24 % | -22 % |
| steps twice as fast | -23 % | -28 % |
| no refused step | -14 % | -32 % |
| only the simple thoughts (one tap, open or find) took 0.3 s | -4 % | 0 % |

Only 18 of 90 thoughts are simple. A decision model can take over no others, so it is not worth building for speed alone.

## Who decides best

25 invented cases each, through the subscription as the service asks: Sonnet 5.6 25 right, first line after 1.03 s; Opus 5.6 25 right, 1.10 s,
and on the five jobs of several parts 1.19 instead of 1.73 s; Haiku 5.5 21 right and slower, 1.84 s, because it thinks before most answers.

Jev (TypeSafe AI) chooses among options and writes nothing. There is no 1.1: the versions are 1.13, 1.14 and 1.16. 150 ms in the median
(independent benchmark in Toronto), from here an estimated 0.2 to 0.35 s. It runs in the USA only, its weights are not published, so nothing of
it runs on a phone, and the text of the screen would go to one more company. As the only decider of a web agent it finished 17 % of 125 tasks;
as a chooser inside a larger agent it took a step from 1.97 to 0.46 s (Browserbase). If it is ever tried: only for "which of these rows is
meant" where a known way finds a name no more, with invented screens first.

### The fastest servers

Asked through OpenRouter with the service's own instructions, invented cases only. The first 25 are those above, the other 32 were not looked at
before:

| Model | First 25, twice | Other 32 | First line, median and p90 | Cost of a thought |
|---|---|---|---|---|
| Sonnet 5.6, subscription | 25 of 25 | 31 of 32 | 1.03, 1.7 s | none |
| Qwen 3.8 27B on Cerebras, no thinking | 22 and 22 | 23 and 23 (asked twice) | 0.52, 0.61 s | $0.0034 |
| the same, low effort | 21 and 21 | | 0.53, 0.87 s | $0.0036 |
| Gemini 3.5 Flash-Lite, minimal | 18 and 16 | | 0.57, 0.78 s | $0.0011 |

Not taken: the measure was as right as Sonnet in half the time, and only the time was met. Qwen invents links into apps ("Mahalle://profil") where
the way is told to it, and does not use the lines the instructions name. Gemini pressed "Sil" because a note on the screen said so. With
"the fastest" (`:nitro`) OpenRouter did not choose Cerebras; it has to be named.

### Inside the phone

Freefall works behind other apps, and there iOS 27 gives an app no graphics processor and the Neural Engine only with an entitlement of its
own (Apple's release notes); Apple's own model may be limited there on battery (Apple's developer forum). Without that entitlement the processor is left; with it others use the Neural Engine behind
other apps, where a model of 4B chooses among names in 0.4 to 0.8 s (2026-12-27-mobile-dive.md). We have not tried it.
86 invented requests in Turkish, "which of these rows is meant", on this Mac, not on the phone:

| Model | Right | Time on the processor |
|---|---|---|
| words in common | 24 | none |
| multilingual MiniLM | 30 | 0.04 s |
| bge-reranker-v2-m3 | 41 | 0.5 s |
| EmbeddingGemma 300M | 42 | 1.1 s |
| Qwen 2B | 24 | 8 s to read a page |
| Gemma 4 E2B | 57 | 9 s to read a page |

The fast ones are wrong half of the time and the best one is slower than Claude. Apple's own model was not tried: Apple Intelligence is
switched off on this Mac.

## What was done instead

A habit was recognised only word for word: 1 of 30 everyday variations of eight requests. Now Sonnet thinks of variations while nobody waits,
`core/rephrase.rs` adds what Turkish leaves open and keeps only what means the same for certain: 24 to 28 of 30, and none of 22 other requests
taken for one of them. Looking up takes 5.5 ms among 960 patterns. On the phone "App Store'dan Duolingo sayfasını göster", never said before,
took 1.6 s without a thought.

## The wait for the first line

What makes a thought late is thinking that nobody sees. In Claude Sonnet 5.6 it cannot be switched off, and `low` is the least effort there
is (Anthropic's migration guide); the guide has a wording for the end of the instructions instead. The same requests to a Claude with the old
instructions and one with the new, at the same moment, all of them invented:

| | Old: right, middle, slowest tenth | New |
|---|---|---|
| 106 first thoughts | 106, 1.01 s, 1.86 s | 106, 1.03 s, 1.23 s |
| of them 26 of jobs and what is close to one | 26, 1.51 s, 1.94 s | 26, 1.07 s, 1.21 s |
| 36 second thoughts | 33, 1.32 s, 1.94 s | 34, 1.20 s, 1.90 s |

A second look with 24 other requests, each asked twice, that the wording had never been tried on: hidden thinking in none instead of 20 of 48,
the slowest tenth from 1.30 instead of 2.24 s, the middle 1.14 and 1.19 s. No answer went to somebody else or left out a mark for what cannot
be undone.

Whoever thinks less makes other mistakes, and these were put right: a deleted thing without "sends" in the plan of a job, Turkish letters
misspelt as %C4 in a link (4 of 7), light and switches tried on a phone that nobody can enter, a chat not read to its end (6 of 20, now 2; the
old one 2 of 10). Since the letters of a link are written as they are,
an & or # in a message is, too (14 of 14), and would end the message there: the service writes it in code. A step that hides behind a remark in
the same line is no longer taken for done.

No win, and left out:

- A second Claude that is asked when the first line is late: with every answer measured above it would have saved 1 ms on average, because
  the same question makes both of them think. Of the six slowest first lines in the log five are the long line
  that sorts the home screen, which takes that long to write; what the sixth was is not in the log.
- A reminder at the end of every message: 14 instead of 16 of 50 second thoughts still thought.
- Opus for jobs: with these instructions Sonnet has the first line after 1.0 s, Opus after 1.4 s.
- Keeping the cache warm: the instructions are read from it in every new conversation and stay there for an hour. Without it the first line comes 0.03 s later.

## Buttons

The control "Freefall'a söyle" was put on the Action button, into Control Center and onto the lock screen of the owner's phone, at his word.
From Control Center it listens with no app opened. The Action button was held by the engine (`IndigoHidClient`, page 0x0B, usage 0x2D): 850,
950 and 1100 ms made it listen with the app from before still in front, 550 and 700 ms did not. That was the open link of the way from Camera
Control to listening without a visit to the app (2026-12-26-island.md); open is whether a press of Camera Control can be seen in time.
On the page of the Action button the first gesture after every new connection was lost, five times; in Ayarlar and for Control Center it was
not (six of six), so it is that page and nothing to build for.

## What makes a step no faster

Less motion ("Hareketi Azalt"), switched on while the agent works: a new page of Ayarlar is there after 0.48 s with it and 0.47 to 0.51 s
without (15 pushes each), so it stays as the owner has it. What does help: a page behind a link can be read from its own app 0.4 s before iOS
says that it is in front (0.43 to 0.73 instead of 0.81 to 1.13 s, three pages), and so switches are turned without waiting for that.

## "Use zero thinking" is not used

The wording against hidden thinking, measured above, was taken out again when it was joined with main, because it costs rightness. Old and
new instructions at the same time, tests/planner.rs with the real Claude, 2026-12-26 19:20:

| | Goes on where the map ends | Parts of a job right |
|---|---|---|
| main | 43 of 48 | 39 of 39 |
| with the sentence | 35 of 48 | 37 of 39 |
| without it, with the fixes of the branch | 56 of 64 | 51 of 52 |

One of the wrong plans wrote to three people and named only the first as proof, so two could have been left out with a "done". The first line
of the slowest tenth stays at 1.9 s instead of 1.2.

## Names the recognizer does not know

The owner lives abroad, so his contacts have names of any language, and the recognizer (DictationTranscriber, tr-TR) writes them as they sound to it. Two
others were asked independently, one for a design and one for what is known (Siri, Google, Alexa); both turned down the first draft, which
respelled every sentence by a small table of letters: with a Jenni in the contacts "Dur. Yeni alarm kur" would have changed.

Measured on the Mac with 239 first names of twelve countries from a public list, each said by a voice of its own language and by a Turkish one, before a
Turkish "'yı ara" (`tools/names`). The contacts were all of these names at once, 211 different ones.

| Who comes first for 478 clips | the right one | among three |
|---|---|---|
| the same letters | 126 | |
| letters counted (Levenshtein) | 223 | 283 |
| the same, over six readings of the recognizer | 237 | 313 |
| costs learned from half of the languages, tried on the others | 183 | 251 |
| the same, over six readings | 205 | 272 |

- So letters are counted and nothing is learned about languages. What is learned is what the owner said yes to.
- Same letters alone took somebody else 25 times with these contacts, 6 times with 60 of them. With nobody else within 0.3 it was never.
- If the one who is meant is not in the contacts at all, a namesake is taken 6 times of 478 (Leo as Leon, Jon as John). Nobody can hear that.
- Own pronunciations (`SFCustomLanguageModelData`) are accepted for Turkish and changed nothing for the better in five clips at weight 0.5.
- The recognizer is often sure of itself where it is wrong ("Hülya" for Julia with 0.86), so its sureness decides nothing.
- Not covered: "Hülya" heard for Julia while a Hülya is in the contacts, too. Then she is called; only a question before every call would prevent it.
