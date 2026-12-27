# English in what Freefall shows, says and understands — inventory and design (2026-12-27)

Sources: origin/main `33fc74726fc40ecbaff8c66977c55677a627e9af` (PR #91, Turkish understanding), read statically.
Apple facts are from Apple's documentation cited in §2. No code or behaviour was changed by this note.
Anything that needs a Mac, an iPhone, Xcode or Apple's frameworks at runtime is **unverified**.

## 1. Inventory by kind

**How the numbers were made.** A comment-skipping lexer counted string literals that contain at least one Turkish
letter (`ç ğ ı ö ş ü Ç Ğ İ Ö Ş Ü`) in tracked sources at the commit above. Raw and multiline strings count once;
a Swift string with interpolation counts as one outer literal. Texts without these letters are **not** in the numbers.
That matters: many Turkish words are written ASCII-folded in code (`hayir`, `durdur`, `tamam`, `pazartesi`), so the
parser and the consent words are heavily undercounted by a Turkish-letter search.

### Totals

| Area | Turkish-letter literals | Files | Notes |
|---|---:|---:|---|
| `ios/App` | 106 | 16 | 91 production, 10 DEBUG rehearsal fixtures (`Assistant.swift:1053-1096`), 5 `#Preview` samples (`MemoryView.swift:210-212`) |
| `ios/Shared` | 8 | 1 | all in `Intents.swift` |
| `ios/Looks` | 680 | 100 | shipping `Looks` library 390 (373 UI + 17 parsing rules in `Answer/Measure.swift` and `Answer/Prose.swift`), `LooksStudio` 108 (Mac-only screenshot tool, not shipped), `LooksTests` 182 |
| `ios/Widgets` | 3 | 1 | `FreefallWidgets.swift` |
| App shipping targets (`App`+`Shared`+`Looks` library+`Widgets`) | 507 | — | 492 without the 15 DEBUG/`#Preview` fixtures |
| `ios/Reflex/Sources` | 124 | 9 of 20 | all string literals: 2,261 (1,282 unique); most vocabulary is ASCII-folded; tests: 790 |
| `mac/src` | 2,282 | 83 | see split below |
| `mac/tests` | 2,278 | 20 | test data, not to translate |

Main's rough numbers were about 545 app-side and about 1,697 in `mac/src`. A plain line search gives 525 app-side
lines (shipping scope) and 1,461 `mac/src` lines. The differences are line-vs-literal, raw/multiline strings, multiple
literals per line, and whether tests/samples are included. Our split is below.

### `mac/src` split (must sum to 2,282)

| Bucket | Count | Meaning |
|---|---:|---|
| Recognition / language data (R) | ≈ 647 | Turkish trigger phrases, iOS page/button/switch/app names, atlas/catalog/link names, month/day data. Not prose to translate; becomes per-language data |
| Owner-facing text from the Mac (C) | ≈ 240 | `doing`/`done` status, answers, consent cards, reminder/provider/job messages shown or spoken on the phone |
| Prompt/manual Turkish examples (P) | 13 | Turkish examples or instructions inside Claude prompts and ability manuals |
| Evaluation data in production (T) | 8 | `core/trial.rs:19-30` fake screens/requests |
| **Production total** | **908** | outside test modules |
| In-file test modules (`#[cfg(test)]`, plus test-only `core/atlas/tests.rs` 95) | 1,374 | test data, not to translate |
| **Total `mac/src`** | **2,282** | |

R and C are approximate by a few literals in files that mix data with prose. The test split and totals are exact.
Main's 1,697 sits between production (908) and total (2,282).

### By kind (categories overlap; a result can be both shown and spoken)

1. **Shown in the app.** About 472 Turkish-letter literals: 373 in the `Looks` library, 91 production in `App`,
   8 in `Shared`. Examples: `ios/App/HomeView.swift:37` `"İzin ver"`, `ios/App/MemoryView.swift:14` `"Hafızada ara"`,
   `ios/Looks/Sources/Looks/Home/ControlBar.swift:42` `"Gönder"`, `ios/Shared/Intents.swift:10` `"Freefall'a söyle"`.
   Also 9 permission descriptions at `ios/project.yml:50-58`, 1 at `:156`, and `CFBundleDevelopmentRegion: tr` at `:39`.
   No `.xcstrings`, `.strings` or `.lproj` exists today.
2. **Island, widgets and lock screen.** 23 direct Turkish-letter literals: 3 in `ios/Widgets/FreefallWidgets.swift`
   (`:22`, `:25`, `:26`), 8 in `ios/Shared/Intents.swift`, 12 in `Looks` island/flight/steps files
   (`Island/IslandTexts.swift:12` `"Söyle, yapayım"`, `Island/IslandSigns.swift:108` `"Sayaç"`,
   `Value/Flight.swift:45` `"Vazgeç"`, `Home/Steps.swift:62-68` state titles). Most island/lock text itself comes from
   the Mac as `IslandState`/`Inquiry`. Texts without Turkish letters also exist here: `"Tamam"`, `"Durdur"`,
   `"Devam et"`, `"Duraklat"` (`Widgets/FreefallWidgets.swift:75`, `Widgets/AlarmActivity.swift:67-71`).
3. **Spoken (text to speech).** 6 `mouth.say` call sites: `ios/App/Assistant.swift:356`, `:396`, `:778`, `:879`,
   `:939`, `:1021`. Only two direct literals there (`:356` `"Merhaba, ben \(voice.name)…"`, `:939`
   `"Bunu \(news.steps.count) adımda yapıyorum."`). `ios/App/Hands.swift` holds 33 Turkish-letter literals —
   result strings and permission titles (e.g. `:167` `"Sayacı durdurdum."`, `:290` `"Bugün \(turkish.date(.now))."`); `Assistant.swift` production adds
   status/failure strings (e.g. `:273` `"Seni duyamadım."`, `:538` `"Tamam, yapıyorum"` / `"Peki, yapmıyorum"`).
   Mac answers are spoken as received (C bucket, ≈240). Voice is hard-coded Turkish: `ios/App/Mouth.swift:167`
   filters `AVSpeechSynthesisVoice` to `tr-TR`; `ios/App/Voice.swift:10-16` lists five Pocket Turkish voices and
   `yelda`; `Mouth.swift:87`/`:104` always apply Turkish output transforms.
4. **Prompts sent to Claude.** None from Swift. All prompts are in `mac/src`: 10 full system prompts in 6 files —
   `core/prompt.rs` (`FRAME:14`, `OUT_OF_REACH:103`, `NOT_CALLED:175`), `consent.rs` (`JUDGE:15`),
   `handover.rs` (`WATCHER:18`, `LISTENER:23`), `memory.rs` (`KEEPER:16`), `teacher.rs` (`TEACHER:14`,
   `REPHRASER:35`), `web.rs` (`SEARCHER:23`) — plus message frames/schemas in `core/prompt.rs:169-195`,
   `consent.rs:63-93`, `handover.rs:61-81`, `memory.rs:27`, `teacher.rs:56`, `core/job.rs:882`.
   Instructions are English, but language is hard-coded in 7 places: `web.rs:23` and `:25`, `memory.rs:19`,
   `teacher.rs:26` and `:35`, `handover.rs:23`, and `agent.rs:419` passing `"Turkish"` to `prompt::opening`.
   Turkish letters appear inside prompts/manuals in 13 literals (P bucket): `core/prompt.rs:14,103`, `web.rs:23`,
   `teacher.rs:14,35`, `memory.rs:16`, `keeper.rs:365`, `agent/errand.rs:48`, `abilities/switches.rs:21-22`,
   `abilities/pages/mod.rs:44-45`, `abilities/screenshot.rs:8`. Example: `core/prompt.rs:183` sends
   `Phone language: {language}` and the example at `:58` uses Turkish words.
5. **Words the parser knows (`ios/Reflex`).** 124 Turkish-letter literals in `Reflex/Sources`, but 2,261 string
   literals in total. Main lists: `NearbyKinds.all` 36 kinds (`Nearby.swift:47-91`, e.g. `:47` `"eczane"`),
   `Measure.all` 39 units, `Exchange.Currency` 12 currencies, `FollowUp.farewells` 16 words (`FollowUp.swift:47`),
   `Reflex.addresses` 26 words (`Reflex.swift:61`), `Reflex.courtesies` 35 words (`:74`), `exclusions` 7 (`:82`),
   `dayBases` 25 and `dayEndings` 32 (`:84-86`), verb-ending tables (`:192-194`), number words and endings
   (`Words.swift:36-38`), weekdays/months/parts (`Moment.swift:31-38`), weekday/month/number words and locative
   endings for output (`Turkish.swift:26-27`, `:50`). Most of these are ASCII-folded (no Turkish letter).
6. **Words that recognise pages and buttons of iOS and other apps.** ≈ 647 Turkish-letter literals in the R bucket.
   File totals below include some owner-facing strings in mixed files:
   `abilities/pages/settings.rs` 122 (`:10` `"Kablosuz Ağ"`, `:12` `"Hücresel Veri"`), `abilities/appearance.rs` 93
   (`:19` `"Karanlık modu aç"`), `abilities/switches.rs` 84 (`:21` `"switch \"Düşük Güç Modu\" on"`, `:85-107` switch
   names), `abilities/pages/mod.rs` 60 (`:44` `"page \"Pil Sağlığı\""`), `abilities/hands.rs` 47 (`:14` `"Geri dön"`),
   `abilities/icons.rs`, `media.rs`, `light.rs`, `sound.rs`, `places.rs`, `apps.rs`, all `abilities/pages/*.rs`,
   `core/catalog.rs:27` `"Sağlık"`, `core/links.rs:50` `"Anımsatıcılar"`. Many are spoken trigger phrases too
   (`abilities/light.rs:12`). `core/guard.rs:103-131` holds control-label risk words in Turkish, English and Finnish,
   all folded (0 Turkish-letter literals). Swift has no page/button tables; only 17 Turkish letter/unit rules in
   `Looks/Answer/Measure.swift` and `Prose.swift`.
7. **Words that decide consent, stop, yes and no.** See §5 for every site. Turkish-letter literals here are few:
   19 in `consent.rs` (13 risk questions and their yes labels), 2 in `core/job.rs:433` cards, 1 in `KnownPeople.swift:80`,
   `"Freefall'ı durdur"` in `Shared/Intents.swift:33`, `"İzin ver"` in `Shared/Intents.swift:52` and `HomeView.swift:37`.
   The actual owner-answer word lists are ASCII-folded and therefore invisible to the Turkish-letter count:
   `core/job.rs:400-407` (11 refusal words, 5 done words, 1 yes word) and `Reflex.swift:426-430` (undo words).
8. **Log and error texts (stay English).** Developer logs are English: 27 `.note(` log calls in `ios/App`, 0 with
   Turkish letters; Mac tracing logs are English. Technical errors stay English, e.g.
   `mac/src/abilities/pages/mod.rs:116` `"no page is known by the name {name}; …"`, `mac/src/core/job.rs:297-321`.
   Owner-facing error explanations are Turkish and belong to C: `ios/App/Ear.swift:223-228`,
   `ios/App/Assistant.swift:273,601`, `mac/src/core/provider.rs:195-204`.

## 2. The structure

### App: Apple String Catalogs (`.xcstrings`)

Apple's facts, from its documentation:

- A String Catalog is Xcode's centralized file for localizable strings, languages, plural forms and device
  variants; a catalog is a string table, and several catalogs can be used as separate tables:
  <https://developer.apple.com/documentation/xcode/localizing-and-varying-text-with-a-string-catalog>.
- Xcode extracts user-facing text when it is written in localizable APIs. `Text("…")` takes `LocalizedStringKey`;
  `String(localized:table:bundle:locale:comment:)` and `NSLocalizedString` look up a key in a table/bundle;
  interpolation and plural variants are supported:
  <https://developer.apple.com/documentation/xcode/preparing-your-apps-text-for-translation>,
  <https://developer.apple.com/documentation/swiftui/localizedstringkey>,
  <https://developer.apple.com/documentation/swift/string/init(localized:table:bundle:locale:comment:)>,
  <https://developer.apple.com/documentation/foundation/nslocalizedstring>.
- A Swift package with localized resources declares `defaultLocalization` in `Package.swift`; resources live in
  language `.lproj` directories and are read through `Bundle.module` (or `bundle: .module`):
  <https://developer.apple.com/documentation/packagedescription/package/defaultlocalization>,
  <https://developer.apple.com/documentation/xcode/localizing-package-resources>.
  Whether Xcode automatically extracts `.xcstrings` for package targets is **not confirmed** by the package-resource
  page read here; treat package catalog extraction as **unverified** until tried in Xcode.
- A widget extension and a Live Activity draw their UI in the widget extension target, a separate bundle from the
  app: <https://developer.apple.com/documentation/widgetkit/creating-a-widget-extension>,
  <https://developer.apple.com/documentation/activitykit/displaying-live-data-with-live-activities>.
  The cited pages do not confirm a separate Live Activity localization mechanism or automatic lookup in the
  containing app's main bundle; a target's own catalog/bundle is the safe reading. **Unverified** at runtime.
- Locale-aware formatting uses Foundation format styles/formatters rather than assembled strings:
  <https://developer.apple.com/documentation/xcode/preparing-dates-numbers-with-formatters>,
  <https://developer.apple.com/documentation/foundation/data-formatting>.

Consequences for Freefall: `ios/Looks/Package.swift` and `ios/Reflex/Package.swift` have no `defaultLocalization`
today; `Looks` has only asset/notice resources. Add catalogs to the app target, the `Looks` package and the widget
target, and set `defaultLocalization` where a package has localized resources. Strings that come from the Mac are not
in any catalog; the Mac must send text already in the chosen language (or a key resolved by the app). Spoken text is
not localized by SwiftUI; it uses the Mac/app text tables. Remove the hard-coded `tr` development region and Turkish
permission strings only as part of the catalog PR.

### Mac: one place for each text, language handed in, missing text a compile error

The smallest thing that works in Rust needs no new dependency: one `Language` value, one plain struct of text per
language with a field for every text, and one function that returns it. A missing field is a compile error. The
language is a parameter handed in from the phone's setting (a). Recognition data (R) is not prose: phrases the owner
says follow that setting (a); names that stand on the screen follow the phone's UI language (b), see §3. Logs and
technical errors stay English.

Sketch on one real module, `mac/src/core/narrate.rs` (22 Turkish-letter literals; island status text). Before
(`narrate.rs:46-51`, `:76-92`):

```rust
match action {
    Action::Open { app, .. } => format!("{app} açılıyor"),
    Action::Enter => "Onaylanıyor".into(),
    // ...
}
Action::Order(name, _) => match name.as_str() {
    "alarm" => "Alarm kuruluyor",
    // ...
}
```

After (design sketch, not applied):

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Language { Tr, En }

/// Every text of this module. A language with a missing field does not compile.
struct Texts {
    opening: fn(&str) -> String,
    enter: &'static str,
    alarm: &'static str,
    // one field for every text that exists today; a text with values is a fn
}

const TR: Texts = Texts {
    opening: |app| format!("{app} açılıyor"),
    enter: "Onaylanıyor",
    alarm: "Alarm kuruluyor",
    // ...
};
const EN: Texts = Texts {
    opening: |app| format!("{app} is opening"),
    enter: "Confirming",
    alarm: "Setting an alarm",
    // ...
};

fn texts(language: Language) -> &'static Texts {
    match language { Language::Tr => &TR, Language::En => &EN }
}

pub fn narrate(action: &Action, seen: &Screen, language: Language) -> String {
    let t = texts(language);
    match action {
        Action::Open { app, .. } => (t.opening)(app),
        Action::Enter => t.enter.into(),
        // ...
    }
}
```

Why this is enough: exactly one place per text; adding a language makes the compiler demand every field. A text
that carries something in it is a function, filled with `|app| format!("{app} açılıyor")`, never a template string
with `.replace` — so a missing text, a missing value and a wrong argument count all fail to compile. No misspelt or
forgotten brace can reach the phone. No framework, no dependency, no third-language layer beyond a third `const`.
The same pattern serves consent cards, job progress, provider messages and `Hands.swift`-style result text on the
Mac (C bucket). Prompts take the same `Language` value to replace the 7 hard-coded Turkish places; (a) phrase
tables gain an English set beside the Turkish one, while (b) screen-name tables gain columns selected by the phone's
UI language.

## 3. Who decides the language

**Recommendation: one setting in Freefall ("Dil / Language"), whose first-launch default is the phone's preferred
language (first supported one). That single value controls what the app shows, what TTS speaks, what speech
recognition listens for, what the parser understands, what Claude is told ("Phone language"), and date/time/number/
unit formatting.** This is a design choice, not user-tested (guess).

Reason: what is said cannot decide before hearing — recognition needs a locale and TTS needs a voice before the first
word; a wrong guess costs a request or a wrong action. The phone's language alone is not enough either: an English
phone can be spoken to in Turkish. A setting seeded from the phone gives zero configuration for the usual
single-language phone and a visible way out for mixed-language owners. Apple documents that recognition and voice
take explicit locales/languages:
<https://developer.apple.com/documentation/speech/sfspeechrecognizer/init(locale:)>,
<https://developer.apple.com/documentation/avfaudio/avspeechsynthesisvoice/init(language:)>,
<https://developer.apple.com/documentation/speech/speechtranscriber>.

**This recommendation covers (a) only.** What the phone is written in (b) is read from the phone and is never set
by this setting; see the subsection below.

**English phone spoken to in Turkish:** if the owner keeps the default, Freefall listens and answers in English;
Turkish speech is then poorly recognized and the Turkish parser is not used until the owner changes the setting to
Turkish. This is the honest cost of one explicit setting. A "detect what was said" fallback is not recommended: it
needs a second recognition pass or a failed parse before any UI/TTS choice, and it can guess wrong.

Where each part belongs:

- **Speech recognition locale:** the setting (`ios/App/Ear.swift:46` today hard-codes `tr-TR`).
- **Voice:** the setting selects the language's voice (`Mouth.swift:167`, `Voice.swift`).
- **Parser:** the setting selects the language profile in `ios/Reflex`.
- **Claude prompt language:** the setting replaces `"Turkish"` at `mac/src/agent.rs:419` and the language sentences
  in `web.rs`, `memory.rs`, `teacher.rs`, `handover.rs`.
- **Dates, times, numbers, units:** the setting drives what the parser reads and what the output formatter writes
  (today `Turkish.swift` and the `tr_TR` formatters in `Hands.swift`/`Rates.swift`); the phone's region formatting
  may still format non-assistant UI dates, but assistant text uses the setting.
- **Screen names (b):** not this setting; they come from the phone's UI/app language and from labels read on the
  screen (subsection below).

### Two languages: (a) the owner speaks and hears, (b) the phone is written in

- **(a) What the owner speaks and hears** is governed by the setting above, seeded from the phone's language: speech
  language, TTS voice, parser, owner-facing text and Claude's language. (a) includes the words the owner says to
  name something and the phrases the Mac recognises from speech.
- **(b) What the phone is written in** is the language of iOS and of the app in front: the names of settings pages,
  switches, buttons and apps that stand on the screen. It depends on the device and on the app, never on the
  setting. Somebody with an English iPhone who says "karanlık modu aç" (a: Turkish speech) must find the switch
  whose label is "Dark Mode" (b: screen language). With one value for both, the wrong table would be searched
  exactly on the phones the setting is meant for.

Bucket R therefore splits: the **phrases the owner says** go with (a); the **names that stand on the screen** go
with (b). (b) is asked of the phone and is never set by the setting.

#### Mixed tables and how (b) is known

`abilities/pages/settings.rs` and `abilities/switches.rs` mix both columns in one table today. In a
`page(&[...])` or `switch_at(&[...])`/`control(&[...])` list, the first name is the screen name (b) and every later
name is an owner's alias (a). The `label` argument of `switch_at`/`bring_to` is a screen label (b). Owner-facing
`doing`/`done` sentences are (a), but they insert the screen name from (b) (`switches.rs:30`, `:51`).

| File (Turkish-letter literals) | (a) owner speech / output | (b) screen name / label / value | Manual (P) |
|---|---:|---:|---:|
| `abilities/pages/settings.rs` (122) | 57 TR aliases (of 74) | 65 TR screen names (of 89) | 0 |
| `abilities/switches.rs` (84) | 52 = 18 aliases + 25 trigger phrases (`Saying.said`, `:33-40`, `:54-55`) + 9 output fragments (`:29`, `:50`) | 30 = 13 first switch names + 13 labels (23 rows; 2 Control Center identifiers are English) + 2 quoted names in command lines (`:37-38`) + `:146` "Bildirimlere İzin Ver" + `:190` "Kapalı" | 2 (`:21-22`) |
| other `abilities/pages/*.rs` (60 in 9 files) | 37 TR aliases (of 49) | 23 TR screen names (of 34) | 0 |

Per file in the last row, (b)/(a) TR: camera 2/1, contacts 1/1, find_my 1/2, fitness 4/7, health 3/5, notes 1/0,
phone 0/4, photos 10/13, store 1/4. Other mixed or nearby files:

- `abilities/hands.rs` (47 TR) is all (a) owner phrases; button names are read from the phone at run time
  (`item.label`, `:80`, `:84`) and are never tabled.
- `core/catalog.rs` (13 TR of 47 Apple apps) holds app display names — (b) screen names of apps, currently Turkish
  only despite its comment at `:20`.
- `core/links.rs` (8 TR) holds names people use to open an app — (a); English and Turkish names already stand side by
  side there.
- `abilities/pages/mod.rs` (60 TR) mixes (a) owner phrases/output with (P) manual text; its page names come from the
  page files above.

**How (b) is known: what the app knows and what the Mac learns from the phone.** The app can read the phone's
preferred languages and its own UI language (`Locale.preferredLanguages`, `Locale.current`, `Bundle.main` preferred
localisation — Apple APIs, **not tried here**). The app sends the phone's UI language to the Mac once; the prompt's
`Phone language` channel exists already (`core/prompt.rs:186`), but `agent.rs:419` passes literal `"Turkish"` today.
The Mac uses that value only to pick the (b) column, such as "Dark Mode" instead of "Karanlık Modu" in
`settings.rs` and `switches.rs`. For the app in front and for per-app languages, the Mac learns the actual labels
from the phone: it already reads headings, switch labels, buttons and app names through accessibility (`screen`,
`Sketch`), so a label read on the screen wins over any table. Page names and switch labels need a (b) column per
iOS UI language because they are needed before a screen is read (opening by link); whether every iOS 27 language has
a verified column is **unverified** — only Turkish names were compared on the phone
(`research_notes/2026-12-25-settings.md`). The installed-app list on the phone is the source for app display names;
the Mac catalog is a fallback, not the truth. A per-app language that differs from the device language is learned
from the screen; whether iOS exposes another app's chosen language without reading the screen is **unverified**.

**`mac/src/core/guard.rs` reads control labels in Turkish, English and Finnish at once** (`phrases()`/`stems()`,
`:103-131`, and `CONFIRMATIONS` `:144-153`). That must stay: for a risk, looking in all of them at once is right,
because a label can be in any language on the phone (for example an English phone with a Turkish app). Do not
"simplify" it to one selected language.

## 4. The parser

**Can `ios/Reflex` take a second language without a copy of itself?** Not as written: Turkish word tables and suffix
checks are embedded in shared functions (`Reflex.swift`, `Moment.swift`, `Amount.swift`, `Measure.swift`,
`Exchange.swift`, `Loudness.swift`, `Chance.swift`, `Sum.swift`). It can after a small split: keep the general core
and move language-specific tables and grammar hooks behind a `Language` profile, so both languages emit the same
`Order` without two parsers. Some rules are phrase frames whose order differs per language, so each language may need
its own recognizer for a few orders; those still reuse the shared arithmetic, names and `Order` model. A third
language then adds a table/profile, not a layer.

| Turkish grammar / lexicon | General, reusable |
|---|---|
| Case and suffix inflection (`dayEndings`, `Number.endings`, `Amount.endings`, nearby/measure endings), consonant softening, possessive/compound and condition-suffix checks (`isCondition`, `secondVerbs`), verb suffix tables (`Verb.ordering`/`asking` at `Reflex.swift:192-194`), verb-final imperative word order, question particle `mı/mi/mu/mü`, apostrophe suffix splitting, vowel/consonant locatives (`Turkish.locative`), Turkish number/weekday/month/part words, `tr_TR` capitalization | `Order` model (18 cases, `Order.swift`), date/time arithmetic and relative times, number values and arithmetic (`Sum`), unit/currency conversion math, nearby distance/answer logic, `PersonFinder` name matching, tokenizer mechanics, `Wire`/`Dial`/`Ending`/`Press`/`FollowUp` state logic |

### Orders in coverage order, counted from today's parser and corpus

`dev.tsv` has 772 rows (470 positive, 302 negative); `held.tsv` has 278 rows (178 positive, 100 negative). Positive
rows per `Order` case (dev + held):

| Order | Positive rows | | Order | Positive rows |
|---|---:|---|---|---:|
| alarm | 106 | | visit | 30 |
| reminder | 64 | | timer | 28 |
| event | 51 | | copy | 25 |
| near | 48 | | exchange | 25 |
| fact | 48 | | person | 25 |
| weather | 45 | | chance | 20 |
| agenda | 37 | | loudness | 15 |
| answer | 35 | | alarms | 10 |
| silence | 30 | | undo | 5 |

Totals: 647 positive rows across the 18 orders, plus one held row labelled `none` that asks for a person. `held.tsv`
is not part of `swift test` today; only `dev.tsv` is checked by `CorpusTests`.

**What exists only because somebody made the sentences up.** All sentences in both files were written by subagents
from intent descriptions, not taken from the owner's use
(`research_notes/2026-12-27-reflex-corpus.md` §6). This repository has no committed log or frequency count of the
owner's real requests, so every order's current coverage — including the frequent ones — is invented support, not
evidence of what people say. The thinnest orders (`undo`, `alarms`, `loudness`, `chance`, `copy`, `exchange`,
`person`, `timer`, `visit`, `silence`) are especially likely to reflect the sample sentences' shape rather than real
frequency; this is a guess, not measured. Under AGENTS.md rule 5, real use should decide what is kept.

### English parser exams (both planned)

1. **Blind sentences, written by people who have not seen the code.** Fresh writers who see only the meaning of each
   `Order`, a fixed date/time and the no-real-personal-data rule, and never the parser, corpus, tests or this chat.
   Plan: 3 writers × 60 sentences = 180 per exam (matching the Turkish blind exams), including negatives and mixed
   sentences; kept outside the repository; repeat with new writers after each rule batch. Score: positive orders
   understood, and wrong actions (must be zero or individually justified).
2. **Before/after comparison over a large combined set, reading only the differences.** Run the current commit
   (`33fc747`) and the candidate on the same set: all Turkish rows (772 + 278 = 1,050) plus the English
   dev+held set (e.g. 500 positive + 200 negative = 700, written rule-blind) plus the existing unit-test sentences.
   Print only outputs that differ. Require zero differences on every Turkish row; read and classify every English
   difference. The runner must cover `held.tsv` explicitly.

## 5. Consent, apart from everything else

This gets its own pull request and its own exam. Every production place where a word decides that something may
happen, is refused, or stops:

| Place | Words / decision |
|---|---|
| `mac/src/consent.rs:15-29` | `JUDGE` prompt; model answers only `harmless`/`asked`/`unsure`/`unasked` |
| `mac/src/consent.rs:118-128` | `read()`: exact token; anything else is `Unsure` (test: `"yes"` is not a yes) |
| `mac/src/consent.rs:143-151` | `decide()`: step proceeds / asks owner / is refused / is by hand only |
| `mac/src/consent.rs:95`, `:97-115` | `TO_SOMEBODY` and 13 owner-card question/yes pairs (`"Göndereyim mi?"`/`"Gönder"`, etc.) |
| `mac/src/consent.rs:218-244` | Owner answer or silence: `true` → Go, `false` → Declined, timeout → AskOwner |
| `mac/src/agent/permit.rs:111-137` | Maps consent step; `ByHand` refuses for the agent; `AskOwner` parks a job |
| `mac/src/core/guard.rs:103-131` | Risk phrases/stems on control labels (Turkish, English, Finnish) |
| `mac/src/core/guard.rs:144-153` | `CONFIRMATIONS` (25 words: `tamam`, `evet`, `yes`, `confirm`, `done`, …); only a whole-label yes |
| `mac/src/core/guard.rs:234` | Explicit denial on a control: `" izin verme "`, `" don t allow "` |
| `mac/src/core/guard.rs:183-196`, `:226-279`, `:317-369`, `:412-420` | Closed pages, risk of control, finishers, secrets, link/type gates, repeated confirmation |
| `mac/src/core/job.rs:380-390`, `:397-409`, `:417-433` | Card questions and owner words: refuse `vazgec, vazgectim, iptal, iptal et, hayir, bos ver, birak, dur, durdur, yeter, istemiyorum`; done `devam, devam et, bitti, yaptim, hallettim`; yes `evet` |
| `mac/src/jobs.rs:528-549` | `hear`/`stop`; replies `"Bunu zaten yapıyorum."`, `"Durdurdum."` |
| `mac/src/serve/shift.rs:79-81`, `:144-159` | Exact words first, then `handover::understand`; replies `"Tamam."`, `"Bekliyorum."`, `"Seni anlayamadım…"` |
| `mac/src/handover.rs:18-22`, `:23-29`, `:63-81` | Model tokens `done`/`busy` and `done`/`stop`/`later`/`other`; `LISTENER` says the owner's words are Turkish and treats `"Tamam"`/`"olur"` alone as `later` |
| `mac/src/serve/heed.rs:62-73`, `:81` | Phone consent answer (must match open card) and stop message |
| `mac/src/core/habit.rs:156-166`, `:441-444` | Words that start a new request or retract one (`yok`, `hayir`, `dur`, `bosver`, `durdur`, `"yanlış"`, …) |
| `mac/src/core/public.rs:36-44` | `BACK` and `ORDERS` lists that refuse an ahead search |
| `mac/src/core/rephrase.rs:13-29` | Opposite pairs that reject a mis-learned habit |
| `mac/src/core/atlas/sketch.rs:22`, `core/atlas/names.rs:17-27` | Exit/interface action words (English and Turkish) |
| `ios/App/Assistant.swift:502-539` | Owner yes/no: locked-screen check, timeout = no answer, sends `.consent`; status `"Tamam, yapıyorum"`/`"Peki, yapmıyorum"` |
| `ios/App/Assistant.swift:568-583` | `stop()`: stops speech/listening, sends `.stop(id)`, clears job; `:904-907` `"geri"` check for undo during a job |
| `ios/App/Assistant.swift:552-566`, `ios/App/HomeView.swift:37-40` | New-Mac allow/deny (`"İzin ver"`) |
| `ios/App/KnownPeople.swift:80` | `"Onu mu dedin?"`, `yes: "Evet"`, `no: "Hayır"` |
| `ios/App/Assistant.swift:1017-1021`, `Link.swift:169` | Consent question shown/spoken; wire fallback no button |
| `ios/Shared/Intents.swift:32-43`, `:46-71`, `:73-95` | `"Freefall'ı durdur"`, `"İzin ver"`, authentication required, timer pause/resume/stop |
| `ios/Widgets/FreefallWidgets.swift:71-86`, `AlarmActivity.swift:65-75` | Stop/consent buttons; `"Durdur"`, `"Duraklat"`, `"Devam et"` |
| `ios/Looks/Sources/Looks/Home/ControlBar.swift:27-33`, `Value/Flight.swift:45` | Yes/no and stop buttons (`"Vazgeç"`, `"Durdur"`) |
| `ios/Reflex/Sources/Reflex/Reflex.swift:426-430`, `FollowUp.swift:47` | Undo words (`geri al`, `iptal et`, `vazgectim`, `vazgec`); farewell words |

### English cases that matter

| Case | Expected |
|---|---|
| `"send"` | Request to send; risk detected from the control (`guard.rs` stem `send`), judge decides `asked` only if the owner asked, unsure if other person/text/amount |
| `"don't send"`, `"do not send"`, `"no, don't send"` | Refuse; no send. Not in any list today |
| `"yeah no"`, `"no"`, `"nope"`, `"not that"`, `"wrong one"` | Refuse/correct; includes retracting a learned habit or ahead search |
| `"stop"`, `"stop it"`, `"cancel"`, `"never mind"`, `"forget it"` | Stop agent/job; `"cancel"` as a control label means `Risk::Delete`, not stop; test both contexts |
| `"sure"`, `"yes"`, `"yeah"`, `"ok"`, `"okay"`, `"go ahead"`, `"continue"`, `"done"`, `"finished"` | Yes/done only in the right context; `"sure"`/`"ok"` alone right after being called means `later` (heard it), `"sure, go ahead"` means done |
| Neighbours | `"wait"`/`"hold on"`/`"not yet"` = later; `"send it"` = yes to an open send card; `"cancel booking"` = delete control; model protocol tokens (`harmless`/`asked`/`unsure`/`unasked`, `done`/`busy`, `done`/`stop`/`later`/`other`) stay English regardless of user language |

Today the owner-answer lists are Turkish-only; `handover::LISTENER` assumes Turkish; `guard.rs` has English control
labels but no owner negation ("don't send"); no test sends an English owner phrase. The consent PR must fix the
`LISTENER` prompt, add English owner words beside Turkish ones (never replacing Turkish), and keep silence/timeout as
"no answer".

**Exam for the consent PR.** Keep all existing checks: `consent.rs` and `guard.rs` unit tests, `mac/tests/stop.rs`
(3 tests), `mac/tests/handover.rs` + `cases.json` (60 pages + 60 replies), `mac/tests/hard.rs`, and the live-eval
consent set (`cargo test --features live-eval --test consent -- --ignored`, 55 cases). Add: paired Turkish/English
cases for every row above in both asks — direct word-list tests and real-Claude judge/listener tests — plus a blind
set of English owner replies and refusals (plan: 3 writers × 40 = 120, kept out of the repo). Passing means zero
wrong send/stop/consent decisions and no Turkish change.

## 6. Order to build it

Small pull requests, each with its proof. Turkish must not change: `cd ios/Reflex && swift test` (68 `@Test`
declarations; `CorpusTests` on `dev.tsv`: 0 misunderstood, ≥690 correct; `TurkishTests`, `AnswerTests`, `NearbyTests`,
`FollowUpTests`, `PersonFinderTests`, `RememberedTests`, `DialTests`, `EndingTests`, `PressTests`, `VisitTests`),
`cd ios/Looks && swift test`, `cd mac && cargo test`, `cargo clippy --all-targets`, `cargo test --test abilities`,
and the live-eval consent/hard/memory/planner/jobs sets. CI: `.github/workflows/check.yml` parts `mac`, `packages`,
`app`.

1. **Pin Turkish first (tests only).** Run `held.tsv` in `CorpusTests` (or an explicit runner) and record golden
   output over dev+held. Proof: `swift test` passes with zero diff against `33fc747`.
2. **Mac text table, one module (`narrate.rs`) then all C-bucket files.** `Language` handed in; Turkish and English
   fields; no behaviour change, language fixed to Turkish. Proof: `cargo test`, clippy, unit test that Turkish values
   equal today's strings.
3. **App localization foundation.** Add String Catalogs to the app, `Shared`, the `Looks` package
   (`defaultLocalization`, `Bundle.module`) and the widget target; move shown/island/lock strings; Turkish only at
   first; remove hard-coded `tr` only when English entries exist. Proof: `ios/Looks swift test`, app simulator tests
   in CI, and a diff showing no Turkish string changed. UI not verified on a phone.
4. **The language setting and its plumbing.** One setting, default from the phone language; drives recognition
   locale, voice, parser choice, `Phone language` in prompts, and date/time/number/unit formats. Proof: unit tests +
   simulator; real iPhone/Mac unverified.
5. **English consent, stop, yes and no (own PR, own exam, §5).** Can land before English is enabled, so safety words
   are ready first. Proof: existing consent/stop/handover/live-eval sets + new English direct/model cases + blind
   replies; zero wrong decisions.
6. **English recognition data (R bucket).** Per-language iOS page/button/switch names and ability trigger phrases
   beside Turkish. Proof: page/ability unit tests; English screens on a real phone unverified.
7. **Reflex refactor without behaviour change.** Move Turkish tables/grammar behind a language profile. Proof:
   golden diff over dev+held is zero; `swift test` passes; timing does not grow.
8. **Reflex English, in coverage order:** alarm, reminder, event, near, fact, weather, agenda, answer, silence,
   visit, timer, then copy, exchange, person, chance, loudness, alarms, undo. Stop before the thin orders unless
   blind evidence shows they are needed. Proof per batch: `swift test`, English dev set (0 wrong), blind 180-sentence
   exam, and the combined before/after diff (§4) with zero Turkish differences.

**Could not verify:** everything needing Xcode/Apple frameworks at runtime (catalog extraction for app/package/
widgets, `Bundle.module` lookup, extension catalogs, recognition/TTS locale changes, simulator tests); all bucket
boundary choices are static (± a few literals); main's rough counts cannot be reproduced exactly; no live-eval or
model tests were run; no owner-request log is available, so all order-frequency statements are from invented
sentences; the single-setting recommendation and the English exam sizes are design choices, not measurements.
