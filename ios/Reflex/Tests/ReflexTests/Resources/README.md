# Order corpora
Data for measuring plain Turkish and English orders in `ios/Reflex`. Sentences are data, not code.

## Files

- `dev.tsv` — 772 sentences used to read the baseline and fix classes.
- `held.golden.tsv` — 278 sentences held back, with the answer the parser gave for each. Run once after the rules are fixed.
- `dev.en.tsv` — English sentences, written from the meaning of each `Order` before the parser. The same columns. Gallons, pints, cups and plain tons differ between Britain and America and are `-`.
- `spoken.golden.json` — not orders but what is read out: about 2,000 made-up texts with what `Turkish` made of them. `SpokenGoldenTests.swift` says how it is written anew.
- `README.md` — this file. How the corpus and rules were made, label corrections, counts, timing and tests are in `research_notes/2026-12-27-reflex-corpus.md`.

## Columns
`id`, `intent`, `sentence`, `expected`

`intent` is an `Order` case in `ios/Reflex/Sources/Reflex/Order.swift` (`alarm`, `timer`, `reminder`, `event`, `agenda`, `weather`, `near`, `fact`, `answer`, `exchange`, `chance`, `loudness`, `alarms`, `silence`, `visit`, `copy`, `person`, `undo`), `mixed` for two requests in one sentence, or `none` for a sentence that only resembles an order.

`expected` uses the short form in `ios/Reflex/Tests/ReflexTests/ReflexTests.swift`:

- `-` = leave to the model (must not act): every negative, `mixed`, `none`, and each sentence whose true meaning is unclear or is not a plain order.
- `alarm YYYY-MM-DD HH:MM [days [..]] [label]`
- `timer SECONDS`
- `remind TITLE [YYYY-MM-DD HH:MM]`
- `event TITLE YYYY-MM-DD HH:MM`
- `agenda YYYY-MM-DD`
- `weather YYYY-MM-DD [place]`
- `near WORD`, `copy TEXT`, `person NAME`, `visit APP`
- `fact time|date|battery|version|storage|loudness`
- answer text as a person would hear it, or `<amount> <FROM> <INTO>` for exchange
- `coin`, `dice`, `any of A...B`
- `louder`, `less loud`, `loud N`
- `alarms`, `undo`
- `silence all`, `silence timers`, `silence the only one`, `silence NAME`, `silence HH:MM[?] [YYYY-MM-DD]`

## Label conventions

- Fixed evaluation time: Thursday 2026-12-24 13:10, Europe/Istanbul.
- `hafta sonu` = Saturday (2026-12-26); `hafta içi` = Monday–Friday.
- A reminder title drops `-mayı/-meyi` and starts with a capital: `... hatırlat` → `Çamaşırları as`.
- A part of day without a clock: morning 09:00, noon 12:00, afternoon 15:00, evening 19:00, night 21:00.
- An appointment or reminder hour without `sabah`/`akşam` that could be morning or evening is `-` (alarm has its own rule in `Moment.swift`).
- `near` is only for the nearest kind of place around the phone; a named reference place, a route, or another kind/quality is left to the model.
- No real names, addresses, phone numbers or real-life times: all people, places and texts are invented.
