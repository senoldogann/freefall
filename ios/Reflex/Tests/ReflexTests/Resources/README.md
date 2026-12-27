# Task 7 corpus (steps 1–5, in progress)

Data for measuring plain Turkish orders in `ios/Reflex`. Sentences are data, not code.
The tests read these files from `ios/Reflex/Tests/ReflexTests/Resources` (`CorpusTests.swift`).

## Files

- `dev.tsv` — 557 sentences used for reading the baseline and for fixing classes.
- `held.tsv` — 278 sentences held back (one third). Run once after the step 4 rules; results below.
- `README.md` — this file.
- Research notes are one file: `research_notes/2026-12-27-reflex-corpus.md`.

Columns of `dev.tsv` and `held.tsv`:

`id`, `intent`, `sentence`, `expected`

`intent` is one of the `Order` cases in `ios/Reflex/Sources/Reflex/Order.swift`
(`alarm`, `timer`, `reminder`, `event`, `agenda`, `weather`, `near`, `fact`, `answer`,
`exchange`, `chance`, `loudness`, `alarms`, `silence`, `visit`, `copy`, `person`, `undo`),
`mixed` for two requests in one sentence, or `none` for a sentence that only resembles an order and must be left alone.

`expected` uses the same short form as `ios/Reflex/Tests/ReflexTests/ReflexTests.swift`:

- `-` = leave to the model (must not act): every negative, every `mixed` sentence, and one genuinely ambiguous sentence.
- `alarm YYYY-MM-DD HH:MM [days [..]] [label]`
- `timer SECONDS`
- `remind TITLE [YYYY-MM-DD HH:MM]`
- `event TITLE YYYY-MM-DD HH:MM`
- `agenda YYYY-MM-DD`
- `weather YYYY-MM-DD [place]`
- `near WORD`, `copy TEXT`, `person NAME`, `visit APP`
- `fact time|date|battery|version|storage|loudness`
- answer text exactly as a person would hear it, or `<amount> <FROM> <INTO>` for exchange
- `coin`, `dice`, `any of A...B`
- `louder`, `less loud`, `loud N`
- `alarms`, `undo`
- `silence all`, `silence timers`, `silence the only one`, `silence NAME`, `silence HH:MM[?] [YYYY-MM-DD]`

Label conventions used when the lists were written:

- Fixed evaluation time: **Thursday 2026-12-24 13:10, Europe/Istanbul**, the same instant used in the
  Reflex tests.
- `weekend` / `hafta sonu` means Saturday (`2026-12-26`); `hafta içi` means Monday–Friday.
- A reminder title drops the `-mayı/-meyi` ending and starts with a capital: `... hatırlat` → `Çamaşırları as`.
- A part of the day without a clock takes the usual hour: morning 09:00, noon 12:00, afternoon 15:00,
  evening 19:00, night 21:00.
- An hour without `sabah`/`akşam` that can be morning or evening is left to the model (`-`) for an
  appointment or reminder. Alarm has its own rule in `Moment.swift` (next of the two hours when no day is
  said; the hour as said when a day is said).

## Counts

- 625 positive sentences (125 each in five lists), 210 negative sentences (42 each).
- Every sentence is unique. No real names, addresses, phone numbers or real-life times: all people,
  places and texts are invented.

## How the sentences were written

Five subagents wrote the raw lists from intent descriptions only: each got the meaning of the `Order`
cases in plain words and was told not to read repository files. Four reported that they did not read any
repository file. One subagent also merged all lists, wrote the expected labels and ran the parser; it had
seen the parser source, so the labeling and the merge were **not** rule-blind. The subagents also share
this conversation, where the parser source appeared, so blind generation cannot be fully proved. No
sentence was copied from the existing tests. If strict blindness is needed later, a fresh session should
re-check with writers who cannot see the code.

## Label corrections

Before the first run (2026-12-27): one label was corrected for an ambiguous sentence
(`şey yarın 6'da antrenman kaydet ajandaya`: without *sabah* or *akşam* the hour is not known, so the
safe expectation is `-`). Two labels were corrected for casing/`?` only, and the expected title of D0446
was fixed (it repeated the word *hatırlat*; the parser leaves that sentence to the model, so the
numbers did not change).

Blind label check of `held.tsv` (before its first run, 2026-12-27): one subagent reviewed all 278 rows
independently against this README, `Order.swift` and the short-form conventions in `ReflexTests.swift`.
It was told not to read parser rules, `dev.tsv`, or earlier chat messages, and it read no parser source.
Limitation: the subagent tool shares this chat, so strict blindness is not proven.

It found 7 rows where the written expectation did not match its independent reading. All 7 were
corrected before any run on `held.tsv`:

- H0018 `her akşam 22'ye alarm kur`: `2026-12-25 22:00` → `2026-12-24 22:00` (22:00 today is still ahead at 13:10).
- H0190 `rehberimdeki Zeynep kim`: `-` → `person Zeynep` (asks which contact Zeynep is).
- H0233 `yarın sekizde spor yapmayı hatırlat`: `remind Spor yap 2026-12-25 08:00` → `-` (hour 8 without `sabah`/`akşam` is ambiguous).
- H0236 `6:00 alarmını iptal et`: `silence 06:00` → `silence 06:00?` (hour 6 without a part word is open).
- H0239 `bugün sabah 7'deki alarmı sil`: `silence 06:00` → `silence 07:00 2026-12-24` (wrong hour; `sabah 7` is 07:00 today).
- H0240 `gece dokuzdaki alarmı sil`: `silence 21:00?` → `silence 21:00` (`gece` fixes the hour).
- H0276 `şey Ankara ertesi gün hava kaç derece`: `weather 2026-12-26 Ankara` → `weather 2026-12-25 Ankara` (`ertesi gün` is the next day).

Five rows were noted as uncertain but left unchanged: H0034 (Celsius wording), H0038 (week wording),
H0068 (hour 8 with *kahvaltı*), H0144 and H0145 (extra words around arithmetic).

## Baseline on `dev.tsv` (fixed time above, `Order` compared by exact short form)

| Result | Count |
|---|---:|
| Correct (249 positives exact + 140 near-misses left alone) | 389 |
| Left to the model (real order, parser nil) | 166 |
| Misunderstood (wrong non-nil order, or acted on a `-` sentence) | 2 |

Run with Swift 6.2 for Linux on an unmodified-repository copy in `/tmp` that carried one compatibility
difference: `Turkish.swift:179` does not compile on Linux as written (`let words = ... .map(words)`
shadows the function); the runner copy used `Self.words($0)` with an explicit closure type. The repository
itself was not changed. With that one-line difference in a copy, `swift build` succeeds and `swift test`
passes 55 tests in 6 suites; `swift build` and `swift test` on the unmodified checkouts fail at
`Turkish.swift:179`. The runner was compiled with `-enable-bare-slash-regex`.

Misunderstood sentences at baseline:

1. `D0127` — "yarın 13'te öğle randevusu ekle" expected `event Öğle randevusu 2026-12-25 13:00`, got `event Randevusu 2026-12-25 13:00`.
2. `D0140` — "şey yarın 6'da antrenman kaydet ajandaya" expected `-` (hour ambiguous), got `event Antrenman 2026-12-25 18:00`.

Left to the model by intent on `dev.tsv` at baseline:
agenda 5, alarm 9, alarms 1, answer 2, chance 7, copy 17, event 4, exchange 4, fact 14,
loudness 1, near 33, person 17, reminder 6, silence 4, timer 2, undo 1, visit 20, weather 19.

## Step 4, first half (2026-12-27)

Rules added:

- **Part of the day next to the clock joins the title.** In `Moment.swift`, a part word (`sabah`, `öğle`,
  `akşam`, `gece`, `öğleden sonra`) that comes right after a clock and before another word stays in the
  title words and sets the part if it was not set before. `13'te öğle randevusu` → `Öğle randevusu`;
  `19'da akşam yemeği` → `Akşam yemeği`; `8'de sabah toplantısı` → `Sabah toplantısı`;
  `öğlen 1'de öğle yemeği` → `Öğle yemeği` (noon stays). A part word before the clock still stays out of
  the title (`bu akşam 7'de Elifsu'yla yemek` → `Elifsu'yla yemek`). `öğle` was removed from the words
  that block a title. Alarm and silence drop such a repeated part word, so their behavior is unchanged.
- **An unclear appointment/reminder hour goes to the model.** In `Moment.swift`, an appointment or
  reminder with clock hour 6, 7 or 8, no part word and no certain clock (a leading zero such as `06:30`)
  returns nil. Alarm is not changed: `yarın 6'da alarm kur` stays `06:00`, and `altıya alarm kur` at
  13:10 stays today `18:00`. Sentences that now go to the model: appointment/reminder with `6'da`,
  `7'de` or `8'de` and no `sabah`/`akşam` (D0140; e.g. `yarın 6'da koşu ekle`, `yarın 7'de kahvaltı
  ekle`, `yarın 8'de spor yapmayı hatırlat`). Sentences that stay understood: hours 1–5 as afternoon
  (`yarın saat 2'de` → 14:00, `3'te` → 15:00, `5'te` → 17:00), hours 9–11 as morning, 12 as noon,
  hours 13–23 and 00 as written, any hour with `sabah`/`öğlen`/`akşam`/`gece`, and leading-zero clocks
  such as `06:30`.
- **Near only from a closed list of kinds.** `ios/Reflex/Sources/Reflex/Resources/nearby.tsv` is the one
  list (36 kinds, with aliases). It is read by `NearbyKinds` in `Nearby.swift` and by the Mac prompt
  (`mac/src/core/prompt.rs`), so the parser, the phone (`Places.near(word)` → `Order.near(word)`) and
  the model use the same word. The phone receives only `text` (the kind word) in `near`; the parser emits
  the canonical word (`petrol istasyonu` → `benzinlik`, `otobüs durağı` stays `otobüs durağı`, `durak`
  stays `durak`). A kind not in the list, a proper name, or a sentence that asks something else about the
  place stays with the model. Fillers and corrections are handled (`pardon`, `yani`, `yok yok ... değil`,
  repeated kind word); mixed sentences with `ve` stay with the model.

Rules tried and dropped:

- Allowing only question-frame words after the marker failed on `yakındaki benzinlik yani akaryakıt
  istasyonu nerede`; changed to also allow a repeated place name or correction of the chosen kind.
- Leaving every ambiguous appointment hour (1–11) to the model was not taken: it would break accepted
  tests for 2, 3 and 5 and make understood sentences worse; only 6–8 are treated as unclear.
- Making alarm also leave an unclear hour to the model was not taken: alarm's next-hour rule is existing
  accepted behavior; appointment now leaves the hour to the model instead.

Result on `dev.tsv` with the rules above (same fixed time, same runner):

| Result | Count |
|---|---:|
| Correct | 425 |
| Left to the model | 132 |
| Misunderstood | 0 |

Left to the model by intent now: visit 20, weather 19, copy 17, person 17, fact 14, alarm 9, chance 7,
reminder 6, agenda 5, exchange 4, silence 4, event 3, answer 2, timer 2, alarms 1, loudness 1, undo 1.
(`near` is 0, and event lost D0127, D0135 and D0140.)

Checks on Linux (Ubuntu 24.04, Swift 6.2): `swift build` passed; `swift test` passed 62 tests in 7
suites (the 55 existing tests plus the new corpus and near/title/hour tests). PR #87 is merged into
`main` and this branch is rebased on it, so the Linux build works on the branch itself. Not run here:
macOS/iOS builds and tests, and the Mac Rust tests (`cargo` was not available). `held.tsv` was not run
in this first half.

## Step 4, second half: weather, fact, alarm, reminder, event, agenda, silence (2026-12-27)

`visit`, `copy` and `person` were not touched. Before the rules, the left-to-model sentences in
`dev.tsv` for these seven intents were:

- **weather (19):** D0531–D0538, D0541, D0543–D0547, D0549, D0551–D0553, D0555. Classes: question
  frames with `mı/mu` (`serin olur mu`, `kapalı mı`, `yağar mı`, `sıcak mı`, `yağmurlu mu`), other common
  weather words (`kar`, `güneş`, `dışarısı`, `havada`, `dışarı çıkabilir miyim`, `bir bak`, `peki`,
  `kısaca`, `ne diyor`), part of day with a day (`akşam hava`, `yarın sabah hava`), corrections/fillers
  (`pardon yarın değil yarından sonra`, `yok yok İzmir değil Ankara`). All 19 are now understood. Other
  questions about weather, places or two requests stay with the model.
- **fact (14):** D0158, D0161, D0162, D0165, D0166, D0168, D0169, D0174, D0175, D0178, D0179, D0182,
  D0183, D0187. Classes: date (`ayın kaçındayız`, `bugün ne günü`, `bugünün tarihi ne`,
  `hangi gündeyiz`, `hangi gün`), time (`pardon saat kaç olmuş`, `ıı saat kaç oldu`, `saat kaçta kaldı`),
  storage (`hafızada ne kadar yer var`, `kaç GB boş alanım var`, `telefonda boş yer kaldı mı`),
  loudness (`ses seviyem kaç`), version (`sürüm numarası nedir`, `şey hangi sürüm yüklü`). All 14 are
  now understood. Unrelated phone questions and facts stay with the model.
- **alarm (9):** D0025, D0030, D0034, D0036, D0039, D0044, D0045, D0046, D0048. Classes: alarm noun
  without a verb (`... alarm`, `... alarmı`), waking without `beni` (`... uyandır`), bare `bir/bi`
  before the alarm noun, a label before the noun (`okul alarmı`), and a corrected hour without a day
  (`pardon sekiz değil yediye alarm kur`). Eight are understood; D0036 is deliberately left to the
  model (see dropped rules). `Alarmı 8'e al`, `Alarm kur` and alarm questions stay with the model.
- **reminder (6):** D0446, D0451, D0453, D0461, D0465, D0467. Classes: accusative `-nu/-ni` on the
  thing (`randevusunu`), dative on an earlier word (`Doruk'a dönmeyi`, `Kerem'e kitabı`), filler and
  correction, and a clock with minutes (`7:45`). All 6 are understood. A dative right before
  `hatırlat` (`Ali'ye hatırlat`) and clauses such as `gerektiğini hatırlat` stay with the model.
- **event (3):** D0123, D0138, D0139. Classes: same weekday meaning today (`perşembe`),
  `günü` inside the title (`doğum günü parti`), and a clock with minutes at hour 8 (`8:30`). All 3 are
  understood. The unclear appointment hours 6–8 without a part word stay with the model.
- **agenda (5):** D0002, D0007, D0010, D0012, D0016. Classes: new anchors (`takvimimdeki`, `ajandam`,
  `etkinlikleri`, `etkinlikler`), `ertesi gün`, same weekday today, asking verb `diyor`, and part of day
  with a day (`yarın sabah programım`). All 5 are understood.
- **silence (4):** D0473, D0478, D0482, D0487. Classes: verb `temizle`, repeated-time alarm name
  (`hafta içi alarmını kaldır`), correction in a clock (`pardon 7 değil 8'deki`), and a duration word
  before a timer noun (`10 dakikalık sayacı`). All 4 are understood.

Rules added:

- **Corrections and fillers are removed before looking at the rest.** `Reflex.withoutCorrections` drops
  `pardon`, a leading repeated `yok`, and `X değil Y` (dropping the corrected word, or two number words
  such as `on beş`) unless `değil` is followed by `mi/mu` (tag question). Used by near/distance/TimeReader
  and inside `silence()`; applied after the early intents so timer/answer/chance keep their old reading.
  Forms fixed on dev (5): D0543, D0555, D0451, D0465, D0482; tests cover `pardon`, `yok yok`, number
  corrections and tag questions. `değil mi` remains a question, not a correction.
- **Day phrases and same weekday.** `TimeReader.day`: `bugünün` → today, `ertesi gün` → tomorrow,
  `yarından sonra` → day after tomorrow, and a weekday equal to today now means today (no longer nil).
  Forms fixed on dev (5): D0162, D0007, D0543, D0010, D0123; tests cover all four phrases.
- **Bare `bir/bi` is not a clock.** `Moment.clock` ignores `bir/bi` unless the number is named or has a
  part; `sabah 8'e bir alarm` reads 08:00, not 01:00. Dev forms D0039, D0045 plus tests (`sabah 7'ye
  bi alarm kur`).
- **Appointment hour rule narrowed.** In `Moment.swift`, only hour 6 and hours 7–8 at minute 0 without
  a part word return nil; `7:45` → 07:45 and `8:30` → 08:30, while `06:30` stays certain by leading zero
  and `6:30` with no part stays nil. Forms fixed: D0139 (8:30), D0461 (7:45), tests `06:30`, `6:30` nil.
- **Part of day with a day is still about the day.** `isAboutDay` allows `moment.part` when `moment.day`
  is set, provided there is no clock, exact clock or repeated days. Forms fixed: D0531, D0532, D0553,
  D0016, plus tests.
- **Alarm noun without a verb, optional `beni`, and a label before the noun.** A verb is optional only
  when nothing else is left after the alarm noun; a wake verb no longer requires `beni`; words before the
  alarm noun can be a short label (`okul alarmı`). Forms fixed on dev (8): D0025, D0030, D0034, D0039,
  D0044, D0045, D0046, D0048; tests add `iş/spor alarmı` and two more waking forms.
- **Reminder dative guard narrowed and accusative fixed.** Only a dative ending on the word immediately
  before `hatırlat` is rejected; `asOrder` strips `-nu/-ni` after a vowel (`randevusunu` → `randevusu`,
  `kitabını` → `Kitabı`); `isPlain` also checks the original last word so `gerektiğini` is rejected.
  Forms fixed on dev (6): D0446, D0451, D0453, D0461, D0465, D0467; tests cover `kitabını`, `doktor
  randevusunu` and the negative `gerektiğini` sentence.
- **`günü` does not block an event title.** Removed `gunu` from the title-blocking words in `telling`;
  `doğum günü parti` keeps `Doğum günü parti`. Forms fixed: D0138 plus tests `doğum günü yemeği` and
  `doğum günü buluşması`.
- **Agenda anchors and `diyor`.** Added `takvimimdeki`, `ajandamdaki`, `ajandam`, `programımdaki`,
  `etkinlikler`, `etkinlikleri` and question word `diyor`. Forms fixed on dev (5): D0002, D0007, D0010,
  D0012, D0016; tests repeat each class.
- **Weather frame words.** Broadened anchors to `hava, havalar, yağmur, kar, güneş, dışarısı, havada` and
  allowed common frame words (`serin, olur, üstü, yağar, peki, kapalı, denize, girilir, sıcak, yağmurlu,
  şu an, hani, yani, kısaca, dışarı, çıkabilir, miyim, diyor, bir, bak, rüzgarlı, soğuk, mi, mu, var,
  söyle, ne, kaç, kadar, nasıl, olacak, durumu, nedir`). Forms fixed on dev (19): all weather left rows
  above; tests cover `mu`, part of day, `dışarı çıkabilir miyim` and `denize girilir mi`.
- **Fact frames.** Date anchors add `tarihi, kaçındayız, kaçıyız, gündeyiz, günü, gün`; asking words add
  `mi, mu, oldu, olmuş, numarası, yüklü, yani`; time accepts `kaç` or `kaçta`; loudness adds
  `seviyem`; storage adds anchor `alanım` and condition `boş`, `kaldı` or (`yer` and `var`). Forms fixed
  on dev (14): all fact left rows above; tests cover date, time, storage, loudness and version variants.
- **Silence: `temizle`, duration timers, repeated names, corrections.** Added verb `temizle`; allowed a
  duration number plus unit before `sayac/zamanlayıcı` (`10 dakikalık sayacı`, `5 dakikalık
  zamanlayıcıyı`, `bir saatlik sayacı`); if the normal silence parse is nil, a repeated-day name before
  a singular alarm noun (`hafta içi alarmını kaldır`, `hafta sonu ...`, `her gün ...`) becomes
  `silence NAME`; corrections are removed inside silence. Forms fixed on dev (4): D0473, D0478, D0482,
  D0487; tests cover all three timer durations, repeated names, `temizle` and correction.

Rules tried and dropped:

- **Correcting an alarm hour with no day or part word.** Dropped for `pardon sekiz değil yediye alarm
  kur` (D0036): the existing alarm rule and accepted test `Altıya alarm kur` at 13:10 give today 18:00
  for an ambiguous bare hour, so the same rule gives 19:00 for seven, while the dev label says
  07:00 tomorrow. The sentence is left to the model instead of choosing a wrong hour. A correction with
  a day or part word still works (test `pardon yarın değil cumartesi sabah 7'ye alarm kur`).
- **Choosing morning for every bare hour 7–11 alarm** to match D0036 was rejected: it would contradict
  the existing next-hour alarm rule and the accepted `Altıya alarm kur` test, and would change hours
  without a model label.
- **Making `dışarı` a weather anchor** was dropped: `dışarı` is only an allowed frame word; `dışarısı`
  and `havada` are the anchors, so `dışarı hava nasıl` still needs a natural anchor word.
- **Rejecting any dative word anywhere before `hatırlat`** (the old broad guard) was dropped: it blocked
  `Doruk'a dönmeyi hatırlat`; only a dative immediately before the verb is rejected now, so
  `Ali'ye hatırlat` still goes to the model.

Result on `dev.tsv` (same fixed time and runner; negative/mixed `-` rows counted as correct when left
untouched):

| Result | Count |
|---|---:|
| Correct | 484 |
| Left to the model (real orders) | 73 |
| Misunderstood | 0 |

Left to the model by intent now: visit 20, copy 17, person 17, chance 7, exchange 4, timer 2, answer 2,
alarms 1, loudness 1, undo 1, alarm 1 (D0036). Weather, fact, reminder, event, agenda and silence have 0
left on dev. Positive correct: 293; expected-`-` rows left alone: 191.

### Held `held.tsv` (run once, after the rules and timing above)

| Result | Count |
|---|---:|
| Correct | 219 |
| Left to the model (real orders) | 59 |
| Misunderstood | 0 |

Correct = 124 positive exact + 95 expected-`-` rows left alone. No wrong or misunderstood sentence; the
full wrong list is empty. Left by intent: visit 10, weather 10, person 8, copy 8, near 5, fact 4, alarms 2,
event 2, exchange 2, silence 1, agenda 1, alarm 1, chance 1, answer 1, timer 1, undo 1, and one held row
whose intent column says `none` but whose label asks for a person (left untouched, counted as left).

### Single-sentence time

Measured on Linux only (Ubuntu 24.04 cloud VM, x86_64, 2 vCPUs reported as AMD Ryzen 7 3800X), Swift 6.2
release build (`swift build -c release`) of a temporary executable that depends on the current
`ios/Reflex`. Input: all 557 `dev.tsv` sentences with fixed `now` 2026-12-24 13:10 Europe/Istanbul; one
warm-up pass; then 200 repeats of each sentence = 111,400 timed calls of `Reflex.order(for:now:)`.
Each call is measured alone with `ContinuousClock`; it includes tokenization, word cleaning, TimeReader
and building the `Order`. It excludes reading the TSV, process start, printing and warm-up. Result:
median **0.1823 ms**, p95 0.8999 ms, p99 1.6218 ms, max 18.0435 ms. The median is below 1 ms; the tail
is from the shared VM. **macOS was not measured.**

Final Linux checks: `swift build` passed; `swift test` passed 65 tests in 7 suites. Not run here:
macOS/iOS builds and tests, and Mac Rust tests (`cargo` not available).
