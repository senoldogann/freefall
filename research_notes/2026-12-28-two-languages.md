# Turkish and English together: hearing, waking, speaking (2026-12-28)

For line 9 of the plan. Collected on the web by a teammate, not tried on a phone, and the sources were not read again unless it says so. What nobody has tried is called open.

## Hearing

- Apple's transcribers take one language each; none finds out the language by itself (developer.apple.com, SpeechTranscriber and DictationTranscriber). Turkish was missing from
  SpeechTranscriber on every Mac that was asked in 2026; no iPhone was. **Open:** ask `supportedLocales` on the phone.
- With whole sentences in turn, the language that was not chosen comes out 93 to 99 of 100 words wrong (appnotair.com, 30 November, on a Mac, by a vendor). English words inside a
  Turkish sentence were measured by nobody.
- What Apple offers for single words is what Freefall uses already for names: `contextualStrings`, and a language model of its own for DictationTranscriber.
- Others run one transcriber for each language and take the surer one, or bring a model that knows many languages, at the cost of its size.

## Waking

- A Vocal Shortcut learns a sound by hearing it three times and asks for no language. Two phrases for the same action, one in each language, should work. **Open:** nobody wrote that he did it.

## Speaking

- Pocket TTS is one model for each language: two models, and whether both can have the same voice is not known. The Turkish one is made by others than Kyutai; its licence has to be looked at
  before anybody but the owner gets the app.
- Supertonic 3 has Turkish and English in one model with the same voices, about 145 MB as int8, licence OpenRAIL-M. Its repository is archived, so nothing in it will be mended.
  **Open:** how its Turkish sounds.

## First steps, each small

1. `supportedLocales` of both transcribers on the phone.
2. Ten sentences with ten to twenty English words that the owner uses, with and without those words as `contextualStrings`.
3. Three sentences of Supertonic 3 in Turkish beside the voice of today, heard by the owner.
