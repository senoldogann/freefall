# How people really speak Turkish to a phone — research notes (2026-12-27)

Sources below are what was read for Task 7 step 1. Facts and hypotheses are kept apart.

## 1. Spoken Turkish has fillers, repairs and freer word order

- **şey** carries self-repair, topic shift, floor-holding and face-saving functions:
  <https://dergipark.org.tr/en/download/article-file/182659>
- A study of self-correction in Turkish conversation lists filled pauses, restarts and editing
  expressions such as *yok, hayır, pardon, aslında, işte, şey, dur*:
  <https://dergipark.org.tr/en/download/article-file/873970>
- Discourse markers (*hani, işte, ee, hıı, ya*) in Turkish:
  <https://dergipark.org.tr/tr/download/article-file/3330660>
- Spoken Turkish grammar reports frequent ellipsis, inversion and freer word order in conversation:
  <https://dergipark.org.tr/tr/download/article-file/173136>
- Regional variation is real (example: Akçaabat women's speech):
  <https://iupress.istanbul.edu.tr/journal/tuded/article/a-linguistic-analysis-of-the-dialect-of-akcaabat-womens-language?id=383058>
  and <https://dergipark.org.tr/tr/download/article-file/649058>

Implication: test sentences need hesitations, mid-sentence corrections, dropped words and reordered
parts. Writing them is a design choice from these findings, not a claim about frequency.

## 2. How Turkish writes numbers, times, suffixes and questions

- TDK: hours and minutes are usually written with digits (`17.30’da`, `11.00’de`); writing out in words is also allowed:
  <https://tdk.gov.tr/icerik/yazim-kurallari/sayilarin-yazilisi>
- TDK: suffixes on proper nouns take an apostrophe (`Ankara’da`, `Türkiye’ye`):
  <https://tdk.gov.tr/icerik/yazim-kurallari/kesme-isareti>
- TDK: the conjunction *da/de* is separate, the locative suffix *-da/-de* is attached; the question particle
  *mı/mi/mu/mü* is written separately:
  <https://tdk.gov.tr/icerik/yazim-kurallari/baglac-olan-da-denin-yazilisi> and
  <https://tdk.gov.tr/icerik/yazim-kurallari/soru-eki-mi-mi-mu-munun-yazilisi>

Consequence for dictation output: the same spoken form can appear as `7'ye`, `7ye`, `7 ye`, `yediye`,
`14:00'e`, `14.00'de`, or with a missing Turkish letter. The corpus includes these forms.

## 3. Voice assistants and Turkish commands

- Google Assistant Turkish help, task/reminder example: "Bu akşam çamaşır yıkamayı hatırlat",
  alarm example: "Sabah 7 için alarm kur":
  <https://support.google.com/assistant/answer/7172842?hl=tr>
- Google Turkish alarm help: "Alarmı yarın sabah 06:00'ya kur", snooze "5 dakika ertele":
  <https://support.google.com/assistant/answer/9275058?co=GENIE.Platform%3DAndroid&hl=tr>
- Google Assistant phones page: "Takvimimde sırada ne var?", "bugün saat 21'de":
  <https://assistant.google.com/intl/tr_tr/platforms/phones>
- Turkish Speech Command Dataset (14 short commands such as aç, kapa, başlat, dur, geri, ileri):
  <https://dergipark.org.tr/en/download/article-file/3900438>,
  <https://www.kaggle.com/datasets/muratkurtkaya/turkish-speech-command-dataset>
- ASR text-error study: <https://dergipark.org.tr/tr/pub/veri/article/641373>
- Turkish command classification study: <https://dergipark.org.tr/tr/pub/bjesr/article/1581590>
- Yandex Alice Turkish support page (lists limits, e.g. calendar events):
  <https://alice.yandex.az/support/tr/station/settings/tr-features>
- Study of multilingual Turkish speakers who had to use other languages with voice assistants (German context, 2024):
  <https://d-nb.info/1335252835/34>

## 4. What could not be verified (hypotheses, not facts)

- No reliable public source was found for `heyecan` being a common dictation result for `hey ajan`, or
  for a representative corpus of real Turkish Siri/Google/Alexa command logs. These wordings are
  treated as plausible test cases, not established frequencies.
- Examples such as "7'ye kur", "sabah yedide kaldır", "5 dakika sayaç" are plausible everyday phrasings
  built from grammar and official examples; their frequency is a guess.

## 5. Where this shows up in the baseline

On `dev.tsv` at 2026-12-24 13:10 Istanbul time: 389 correct, 166 left to the model, 2 misunderstood
(`ios/Reflex/Tests/ReflexTests/Resources/README.md` has the exact list). Most left-to-model sentences are phrasing variants of handled intents
(weather, fact, chance, agenda, alarm) and the four `Order` cases that `Reflex` has no rule for at all
(`near`, `visit`, `copy`, `person`).

After the first half of step 4 (part-of-day title, unclear appointment hour, closed `near` list):
425 correct, 132 left to the model, 0 misunderstood. `near` is fully understood (33 of 33) from the
closed word list shared with the Mac prompt. Details and label corrections are in the corpus README.

After the second half of step 4 (weather, fact, alarm, reminder, event, agenda, silence; `visit`, `copy`
and `person` untouched): `dev.tsv` has 484 correct (293 positive exact + 191 expected-`-` left alone),
73 left to the model, 0 misunderstood. Weather, fact, reminder, event, agenda and silence have no left
sentences on dev; the one alarm left is D0036, where the label asks for 07:00 but the existing alarm
next-hour rule and accepted test (`Altıya alarm kur` at 13:10 → 18:00) give 19:00. It is left to the
model rather than guessed.

`held.tsv` was run once after the rules and timing measurement: 278 total, 219 correct (124 positive
exact + 95 expected-`-` rows untouched), 59 left to the model, 0 misunderstood (empty wrong list).
Left by intent: visit 10, weather 10, person 8, copy 8, near 5, fact 4, alarms 2, event 2, exchange 2,
silence 1, agenda 1, alarm 1, chance 1, answer 1, timer 1, undo 1, plus one row labelled `none` that
asks for a person.

Single-sentence time (Linux only, Ubuntu 24.04 cloud VM x86_64, 2 vCPUs reported as AMD Ryzen 7 3800X,
Swift 6.2 release build): 557 `dev.tsv` sentences, one warm-up pass, 200 repeats each (111,400 calls),
fixed now 2026-12-24 13:10 Europe/Istanbul, `ContinuousClock` around `Reflex.order(for:now:)` only
(includes tokenization, cleaning, TimeReader and building the Order; excludes TSV reading, startup,
printing and warm-up): median 0.1823 ms, p95 0.8999 ms, p99 1.6218 ms, max 18.0435 ms. macOS was not
measured. Linux Swift 6.2 `swift build` passed; `swift test` passed 65 tests in 7 suites. Mac Rust tests
were not run because `cargo` is not available.

## 6. How the corpus was made (moved out of the data README)

Five subagents wrote the raw lists from intent descriptions only: each got the meaning of the `Order`
cases in plain words and was told not to read repository files. Four reported that they did not read any
repository file. One subagent also merged all lists, wrote the expected labels and ran the parser; it had
seen the parser source, so the labeling and the merge were **not** rule-blind. The subagents also share
this conversation, where the parser source appeared, so blind generation cannot be fully proved. No
sentence was copied from the existing tests. If strict blindness is needed later, a fresh session should
re-check with writers who cannot see the code. The corpus has 625 positive sentences and 210 negatives,
all unique; no real names, addresses, phone numbers or real-life times.

Label corrections before the first run (2026-12-27): one ambiguous appointment label changed to `-`
(`şey yarın 6'da antrenman kaydet ajandaya`); two labels for casing/`?` only; D0446's title fixed (it
repeated `hatırlat`). Blind check of `held.tsv` before its first run: one subagent read all 278 rows
without parser rules, dev rows or earlier messages (limited because the subagent shares this chat). It
found 7 wrong labels, all corrected before any run: H0018 (`her akşam 22'ye alarm kur` → today 22:00),
H0190 (`rehberimdeki Zeynep kim` → `person Zeynep`), H0233 (`yarın sekizde spor yapmayı hatırlat` → `-`),
H0236 (`6:00 alarmını iptal et` → `silence 06:00?`), H0239 (`bugün sabah 7'deki alarmı sil` → `silence
07:00 2026-12-24`), H0240 (`gece dokuzdaki alarmı sil` → `silence 21:00`), H0276 (`şey Ankara ertesi gün
hava kaç derece` → `weather 2026-12-25 Ankara`). Five were uncertain and left unchanged: H0034, H0038,
H0068, H0144, H0145.

Baseline on `dev.tsv` (2026-12-24 13:10 Europe/Istanbul): 389 correct (249 positives exact + 140
near-misses left alone), 166 left to the model, 2 misunderstood: D0127 (`yarın 13'te öğle randevusu ekle`
expected `Öğle randevusu`, got `Randevusu`) and D0140 (`şey yarın 6'da antrenman kaydet ajandaya`
expected `-`, got `event Antrenman`). Baseline left by intent: agenda 5, alarm 9, alarms 1, answer 2,
chance 7, copy 17, event 4, exchange 4, fact 14, loudness 1, near 33, person 17, reminder 6, silence 4,
timer 2, undo 1, visit 20, weather 19.

Step 4 first half: a part of day right after a clock joins an event title only in the old rule (`13'te
öğle randevusu` → `Öğle randevusu`, `19'da akşam yemeği` → `Akşam yemeği`, `8'de sabah toplantısı` →
`Sabah toplantısı`); an appointment or reminder at hour 6, 7 or 8 with no part word and no leading zero
goes to the model; `near` used a closed list shared with the Mac prompt. Result: 425 correct, 132 left,
0 misunderstood; `near` 33/33. Dropped: leaving all ambiguous hours 1–11 to the model (would break 2, 3,
5); making alarm leave hour 6–8 to the model (alarm's next-hour rule is accepted behaviour).

Step 4 second half: `visit`, `copy`, `person` untouched. Dev left-to-model classes before the rules:
weather 19 (D0531–D0538, D0541, D0543–D0547, D0549, D0551–D0553, D0555: `mı/mu` frames, weather words,
part+day, corrections), fact 14 (D0158, D0161, D0162, D0165, D0166, D0168, D0169, D0174, D0175, D0178,
D0179, D0182, D0183, D0187: date/time/storage/loudness/version), alarm 9 (D0025, D0030, D0034, D0036,
D0039, D0044, D0045, D0046, D0048: verbless noun, waking without `beni`, bare `bir/bi`, label before
noun, corrected hour), reminder 6 (D0446, D0451, D0453, D0461, D0465, D0467: `-nu/-ni`, earlier dative,
filler/correction, 7:45 key), event 3 (D0123, D0138, D0139: same weekday, `günü` in title, 8:30 minutes),
agenda 5 (D0002, D0007, D0010, D0012, D0016: new anchors, `ertesi gün`, same weekday, `diyor`, part+day),
silence 4 (D0473, D0478, D0482, D0487: `temizle`, repeated-day name, correction, duration timer).

Rules added: shared `withoutCorrections` (`pardon`, leading `yok`, `X değil Y`; `değil mi` stays a
question); `bugünün`, `ertesi gün`, `yarından sonra`, same weekday = today; clock `bir/bi` and
`7:45`/`8:30` refinement; part+day counts as about a day; alarm verb optional, `beni` optional, label
before noun; reminder dative guard narrowed and `-nu/-ni` stripped, original last word checked so
`gerektiğini` rejected; event `günü` no longer blocks title; agenda anchors + `diyor`; weather anchors +
frame words with `mı/mu`; fact date/time/storage/loudness/version frames; silence `temizle`, duration
timers, repeated names, corrections. Dropped: alarm hour correction with no day/part (D0036 left to
model because existing next-hour rule and `Altıya alarm kur` test give 19:00 while label says 07:00);
morning for bare hours 7–11 (same conflict); `dışarı` as anchor (frame word only); old broad reminder
dative guard (blocked `Doruk'a dönmeyi`). Result then: dev 484 correct, 73 left, 0 wrong; held 219
correct, 59 left, 0 wrong; timing median 0.1823 ms (old build); tests 65 in 7 suites.

## 7. Follow-up after Mac run (2026-12-27, PR 91)

1. **Named place is not the phone's place.** Removed `isDirection` from `Nearby.swift`: any word before
the marker that is not a frame word now sends the sentence to the model, even if it matches a place
kind. Dev labels corrected: D0266 `havaalanına en yakın otopark nerede` `near otopark` → `-`; NearbyTests
updated. Held labels checked without running: H0125 (`en yakın Zeynep Kafe`), H0130 (`postane` not in
the closed list) and H0133 (`yakındaki Alev Fırın`) changed from near to `-`.
2. **Route is not where.** Removed `nasil`, `gidilir`, `gidebilirim`, `giderim` and `buyuk` from the near
frame. A frame word stays only when removing it leaves the same answer. Dev labels corrected: D0259
(`... pardon büyük market`) and D0261 (`... nasıl giderim yani nerede`) from near to `-`; tests add
main's four sentences and similar negative cases (reference place, route, quality, two requests).
3. **Mac prompt restored.** `mac/src/core/prompt.rs` is back to the old `near` wording (any bare Turkish
kind or name, no closed list, no `web` instruction). The list now lives only in `NearbyKinds` in
`Nearby.swift`; `Resources/nearby.tsv` and the Swift package resource are gone, and there is no silent
`try?` fallback.
4. **Part of day in a title.** A part word after a clock joins the title only when it forms a compound
noun with the next word (a third-person possessive ending: `yemeği`, `toplantısı`, `randevusu`, `dersi`,
`vardiyası`, `nöbeti`), not for bare nouns (`saat 8'de akşam toplantı` → `Toplantı` at 20:00; `akşam
yemeği` stays). Bare words ending i/u (`toplantı`, `parti`, `kahvaltı`, `randevu`, `menü`) are excluded.
The rule holds in the title tests, dev and held labels. It is a suffix check without a dictionary, so a
rare bare title noun ending in i/u outside that small list could be read as compound; no such case is in
the corpus. A subagent wrote 10 sentences for each of the three sentence classes (reference place,
route/quality, part of day/title) from meaning only, without reading the code; the useful ones are in
the tests.

Small fixes: `ended`/`ends` merged into one function; duplicate `bulunur` and `civarında` entries
removed; `CorpusTests` no longer counts rows/columns, runs the parser on `dev.tsv`, asserts zero
misunderstood and at least 484 correct; the data README now only describes the data (40 lines).

Final results: `dev.tsv` 484 correct (290 positive exact + 194 expected-`-` left alone), 73 left to the
model, 0 misunderstood. `held.tsv` run once after the fixes: 222 correct (124 positive exact + 98
expected-`-` left alone), 56 left, 0 misunderstood (wrong list empty); left by intent: visit 10, weather
10, person 8, copy 8, fact 4, alarms 2, event 2, exchange 2, near 2, silence 1, agenda 1, alarm 1, chance
1, answer 1, timer 1, undo 1, plus one `none` row.

Final single-sentence time (same Linux-only method, clean build): 557 `dev.tsv` sentences × 200 repeats =
111,400 calls, median 0.1778 ms, p95 0.8721 ms, p99 1.5442 ms, max 22.4939 ms; macOS not measured. Linux
Swift 6.2 `swift build` passed; `swift test` passed 66 tests in 7 suites. Mac Rust tests were not run
(`cargo` not available).

## 8. Guard restoration and unseen classes (2026-12-27, PR 91)

Main ran PR 91 on a Mac: 66 tests passed, the four follow-up fixes were correct. On 180 unseen sentences
main understood 23 of 45 plain orders (we 25) but made 2 wrong jobs on 135 non-order meanings while we made
7. Dev size had removed guards. Guards restored:

- Alarm waking requires `beni`; without it `toplantıyı kaldır`, `Ali'yi kaldır`, `çocukları uyandır` and
  `saat altıda kaldır` go to the model. Alarm label only with `için` or one word before the alarm noun
  (`okul alarmı`); `Elif'in telefonuna ... alarm` and `alarm sesi kur` go to the model.
- Reminder only accepts the owner's own task: dative recipient alone is not enough; `-mayı/-meyi/-mamı/
  -memi/-mak/-mek` decide own task, while `-masını/-mesini`, imperatives (`içsin`, `ölçsün`) and an
  undecided last word with a dative go to the model. `hatırlat Zeynep'e ... içsin` (verb not last) goes.
  Own task with a dative name (`Ayça'ya hediye almayı`) still works. Name-dropped loose dative scan no
  longer counts an apostrophe word's plain stem (`Ayşe'yi`).
- Silence: a single timer (`10 dakikalık sayacı kapat`, `5 dakikalık zamanlayıcıyı iptal et`) goes to the
  model; only plural/all timer phrases (`bütün sayaçları kaldır`, `sayaçların hepsini iptal et`, `tüm
  zamanlayıcıları kapat`) return `silence timers`. `repeatedName` removed, so `hafta içi alarmını kaldır`,
  `hafta sonu alarmını sil`, `her gün alarmını kapat` go to the model. New supported: `adı ilaç olan
  alarmı sil` → `silence ilaç`, `yedi buçuk alarmını kaldır` → `silence 07:30?`, `kurulu ne kadar alarm
  varsa hepsini sil` → `silence all`. Named alarm keeps the sentence's case (held H0241 lowercase okul).
- Appointment/reminder hours 7 or 8 with any minutes and no `sabah/akşam` go to the model (`yarın 8
  buçukta sinema ekle takvime`, 7:45). More than 6 minutes at 7/8 with `sabah`/`akşam` still works.
- Loose facts `yer var mı`, `saat kaçta`, `ios yüklü mü` alone go to the model; anchored versions stay
  (`hafızada ne kadar yer var`, `saat kaçta kaldı`, `iOS sürümünü söyle`).
- Condition suffixes `-sam/-sem/-san/-sen/-sa/-se` are model-leading words (`boşsam kuaför` is not a
  title); uppercase names and `akşam`/common nouns are guarded so `Ayşe ile toplantı` and `akşam yemeği`
  stay titles.
- Kept: near, compound titles, `ertesi gün`, `yarından sonra`, agenda words, and `X değil Y` place/day
  corrections.

Unseen classes added: repeated weekdays plus spoken hour/minutes (`hafta içi her sabah altı kırk beşe alarm
kur`, `hafta sonu her sabah yedi on beşe`, `hafta içi her akşam yedi buçuka`, `salı ve perşembe sabah altı
on beşe`); day-of-month ordinals (`ayın 29'unda`, `ayın otuzunda`, `ayın otuz birinde`, `ayın üçünde`);
all-timer/all-alarm/named/half-hour silence forms above; agenda `programımı` (`pazartesi günü programımı
oku`); timers `altı dakika say`, `on iki dakika geri say` (plus `geri sayım başlat` already supported).

Subagent writers who did not read code wrote 10+ trigger sentences per rule (alarm wake/label, reminder
own/other, 7/8 minutes + conditions, silence, repeated days/ayın, agenda/timer). Every produced sentence was
run; none needed dropping. One early rule tried as a plain suffix clause list falsely caught `akşam`
(`akşam yemeği`, `Ayşe`), so it stayed with a guard for uppercase names/common nouns. Dropped rules:
old single-timer → all-timers mapping and `repeatedName` fallback (both were wrong-job sources).

Dev labels corrected for restored guards: D0139 (8:30 event) → `-`, D0461 (7:45 reminder) → `-`, D0478
(repeated-day alarm name) → `-`, D0487 (single timer) → `-`. Held label H0242 (single timer) → `-`; held
was run once after all changes. 105 new rows D0558–D0662 added to `dev.tsv`: main's 13 wrong sentences +
main's own-task contrast + 10 similar sentences per type + blind-class representatives + loose facts.

Final results: `dev.tsv` 662 total, 586 correct, 76 left to model, 0 wrong. `held.tsv` 278 total, 221
correct, 57 left, 0 wrong. Timing (Linux only, clean release bench, 662 sentences × 200 repeats = 132,400
calls): median 0.1875 ms, p95 0.8745 ms, p99 1.5817 ms, max 6.9004 ms; a 100-repeat run gave median 0.1911
ms. Linux Swift 6.2 `swift build` passed; `swift test` passed 67 tests in 7 suites. Mac/iOS/Rust tests were
not run (`cargo` not available). PR 91 stays draft on `feat/turkish-orders-dev`.

## 9. Main's blind set of 180 and four rules (2026-12-27, PR 91)

Main measured PR 91 on a Mac with 180 sentences from three new writers, written for Tuesday 2027-01-12 16:40:
main understood 23 of 74 plain orders, we 34; on all 180 main made 0 wrong jobs, we 5. The five wrong
sentences and four rules are now fixed in the parser and in `dev.tsv`:

- Exclusion next to a day always goes to the model: `hariç`, `dışında`, `haricinde`, `değil`, `ama`,
  `sadece`, `yalnız`. `çarşamba hariç hafta içi her sabah yedide alarm kur` no longer rings on Wednesday nor
  names the alarm `Hariç`. A compound name (`okul alarmı`, `ilaç alarmı`) is allowed only before the
  possessive noun; bare `alarm kur` takes no single-word name. Explicit `için` labels stay.
- `X değil Y` is corrected only when both sides are days, both are listed place kinds, or both are
  location-suffixed cities (`İzmir'de değil Ankara'da`). Other corrections (calendar name, title name,
  number/hour) go to the model. `withoutCorrections` is gone; the narrow correction replaces it.
- A day of the current month that has already passed (`ayın onunda` on the 12th) goes to the model; it no
  longer rolls to the next month. Today and later days in the month work.
- A reminder or event title that ends in `o`, `bu`, `şu`, `onu`, `bunu` or carries a second finite verb
  goes to the model (`Berk'in doğum günü ... o`, `Kargoyu almayı unutmayayım`).

Unseen classes added in frequency order: a name after the command (`alarm kur adı spor olsun`, `alarm koy
adı fırın`); day chains without `ve`, plural weekdays and `her X ve Y` (`pazartesi çarşamba cuma`,
`salıları ve perşembeleri`, `her cumartesi ve pazar`); spoken `geçe`/`kala` clocks with `uyandır` and
`çalsın` (bare `uyandır` only with `beni` or a spoken `geçe`/`kala` minute, so `yarın sabah 7'de uyandır`
stays with the model); trailing fillers `gitsin`, `bakalım`, `bakayım`, `ya`, `-sana`, `-ıver`; reminder
verb `unutturma`; agenda `ne yazıyor`, `neyim var`, `bir şeyim var mı`; near `benzinci`, `neresi`, `en
yakını`; fact `sürümündeyim`, `kalmış`.

Rule-blind writers produced ten trigger sentences for each new rule (exclusion/compound name, narrow
correction, past day of month, title ending, named alarm, day chains, spoken clocks, fillers/`unutturma`,
agenda/near/fact). All were run; the one sentence that only left a noun task (`Akşam ilacımı hatırlatıver
bana`) stays with the model instead of making a wrong job, and `Kerem'in doğum günü ...` lost a corrupted
`günü` title after the accusative shortening was limited to longer stems.

Cleanup in the same turn: two timer sets became one prefix check plus a plural test; unused `durationUnits`
removed; `silence` returns the request directly; the long comment in `Moment.swift` split in two. Dropped
rules: number/hour and name corrections in `X değil Y`, compound label before bare `alarm kur`, bare
`uyandır` with a plain clock, and rolling a past day of the month to the next month.

Dev labels corrected for the narrower correction: D0036, D0465, D0482, D0555 to `-`; held H0022 to `-`.
103 new rows D0663–D0765 added: main's five wrong sentences, `ayın onunda`, 91 writer sentences for the
nine rules, main's day-chain examples, agenda phrases and a today boundary `ayın yirmi dördünde`.

Final results: `dev.tsv` 765 total, 692 correct, 73 left to model, 0 wrong. `held.tsv` 278 total, 222
correct, 56 left, 0 wrong (run once after all changes). Timing (Linux only, clean release bench, 765
sentences x 200 repeats = 153,000 calls): median 0.2114 ms, p95 0.8212 ms, p99 1.5545 ms, max 12.7244 ms.
Linux Swift 6.2 `swift build` passed; `swift test` passed 68 tests in 7 suites. Mac/iOS/Rust tests were not
run (`cargo` not available). PR 91 stays draft and gets the new commit.

## Three exams by writers who knew nothing of it (Mac, 2026-12-27)

`dev.tsv` and `held.tsv` come from the same writers, and rules that passed both still did wrong things. So three times three new writers wrote 180 sentences each, for
another day and hour, without having seen the rules, the corpus or the talk. They are kept out of this repository, so that nobody aims at them.

| | Plain orders understood, before and after | Acted upon wrongly, before and after |
|---|---|---|
| First (25 December 13:10) | 23 and 36 of 45 | 1 and 0 |
| Second (12 January 16:40) | 23 and 46 of 74 | 0 and 0 |
| Third (18 March 09:20), run once before the last two small rules | 23 and 33 of 85 | 3 and 0 |

The third is the honest one: nobody had been told anything of it. Four sentences of it came into `dev.tsv` afterwards with "-".
