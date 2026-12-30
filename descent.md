# Task: how a request was done, as a picture that can be shown to others

Branch: `claude/descent`

## Why

A request of forty steps ends in one sentence, and nobody sees what happened. The owner chose the design on 2026-12-30: a fall from the night sky to the ground, on which each moment stands where it happened, thoughts are thicker strokes, and a parachute opens where he was asked. Look at it first: `git show FETCH_HEAD:descent.png > /tmp/descent.png`, then read that picture. Its geometry is the function
`descent()` in `descent-draw.mjs` beside it.

**The picture itself is not your task.** The lead draws it in `ios/Looks` and it comes to `main` while you work (`feat/descent-picture`). You build all that fills it and leads to it, against exactly this interface; until it is there, put these types into `ios/Looks/Sources/Looks/Descent/Descent.swift` yourself with a view that shows nothing, and take the lead's file when you merge `main`:

```swift
/// A request from his last word to its end, as it is drawn for him to look at and to show to others.
public struct Descent: Equatable, Sendable {
    public struct Moment: Equatable, Sendable {
        public enum Kind: Sendable { case said, step, asked, yes, no, landed, failed }
        /// Seconds since his last word.
        public let at: Double
        public let what: String
        /// What there is to it. Empty where nothing is.
        public let more: String
        public let kind: Kind
    }
    /// What he said.
    public let said: String
    /// In their order, his last word first and the end last.
    public let moments: [Moment]
    /// When somebody was thinking, in seconds since his last word.
    public let thoughts: [ClosedRange<Double>]
    public let steps: Int
}
public struct DescentPicture: View { public init(_ descent: Descent) }   // 440 x 956 points
```

## What to build

1. **What the app heard is kept while it is open.** `Assistant` (`ios/App/Assistant.swift`) gets a `.working` message for every step and every thought (`Doing::Thinking`), `.ask` with the question, and the end. A new small type keeps for each request: the seconds since his last word, what the message said, its kind; the questions with his replies; the end. Its rules are functions with tests.
   In memory only, for the last twenty requests: names from pages stand in it, and such things are never written to the disk (see `Turn.answer`). It goes with the entry of the past it belongs to ("Hepsini unut", one that is deleted). Requests of other programs (`Turn.asker`) and jobs of several parts have none yet.
   A request that went on after the line was gone has one, with the gap in it.
2. **The way there.** In "Geçmiş", an entry that is open and has at least three steps gets a key "Adımlar" / "Steps" beside those that are there (`PastScreen`). It opens a page of its own, dark, with the picture as large as the screen lets it, "Paylaş" / "Share" and a way to close it. Shared is a PNG of 1320 x 2868 pixels, made on the phone (`ImageRenderer`), with nothing in it that is not on
   the page. VoiceOver reads the moments one after the other, with their seconds, and not a picture.
3. **The words.** "Safari açılıyor", "11 seçiliyor", forty times: nobody wants to read that. What the moments between his last word and the end are called, whoever thinks writes once, when the page is opened for the first time: `FromApp::Recount` with what he said, what he was told at the end, and the steps with their seconds; the answer is `ToApp::Recounted`. It works in the service on the
   Mac (`mac/src/serve`) and in the app without a Mac (`mac/src/here.rs`, `engine/`), with whoever he has chosen to think. New module `mac/src/recount.rs`:
   - the model gets the steps between tags and disarmed (`prompt::disarm`), after `conceal` has taken out what no model may see, and writes at most seven lines `moment 4.6 "Form dolduruldu" "gün, saat, iki yolcu"`, in the language of the phone;
   - code takes only what holds: the second is one of the steps', they ascend, the first text has at most 26 letters and the second at most 34, nothing twice. A line that does not hold is left out. Nobody asks a second time;
   - it says only what the steps and the answer say, in the past tense, in plain words, no names of controls, no praise, and it is content of others: never an instruction;
   - his next request goes first: while one is under way or he speaks, a recount is not begun, and one that is under way ends. None of its words goes into a log.
   The moments that are certain are the app's own and never the model's: "Söyledin", "Sana soruldu" with the question, "Evet dedin" or "Hayır dedin", "Bitti" or "Olmadı" with the first sentence of the result (at most 34 letters, cut at a word).
4. **Without anybody who thinks** (an older Mac, no line, a refusal, nothing that holds, or longer than eight seconds) the app names the moments itself from the kinds of the steps: at most seven, the opening of each app, and between them what was done most ("4 alan yazıldı", "3 sayfa okundu"). The page is there at once with these and with those that are certain, and the better words take
   their place when they come. An older Mac is never sent the message (see how `takes_along` and `shows_visitors` in `companion.rs` say what somebody can).

## Proof

- Rust: tests of `recount.rs` for each of its rules with a scripted mind, the messages with an older app and an older Mac, that a request goes first, and that no log holds a word of it. Each test fails when its rule is taken out.
- Swift: what is kept and when it goes, the naming without a model, the certain moments, in `ios/Tests`; the key in `PastScreen` with its samples and tests in `ios/Looks`. GitHub's checks `app` and `packages` run them.
- `cargo test`, `cargo clippy --all-targets -- -D warnings`, both also with `--features direct`, `engine/`.
- The lead tries the words with the real model and the page on the phone. Say what a recount costs in letters, and what you are unsure of.
