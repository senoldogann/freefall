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
