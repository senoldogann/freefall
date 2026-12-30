# Task: "Siri, tell Freefall …"

Branch: `claude/siri-tells-freefall`

## Why

The owner does not want to compete with Siri but to work together with it. Today Siri can only open Freefall's microphone (`TalkIntent`, `CallIntent` in `ios/Shared/Intents.swift`, their phrases in `ios/App/Shortcuts.swift` and
`AppShortcuts.xcstrings`): he calls Siri, says "Freefall dinle", waits, and only then says what he wants. Wanted: he says it to Siri, and Freefall does it, with the phone in the pocket, on AirPods, in the car, behind any app.

## Part 1: what iOS 27.2 allows. Look it up first, and write it down

`research_notes/2026-12-30-siri.md`, one page, in the way of the notes beside it (read `research_notes/README.md`, `2026-12-25-triggers.md` and `2026-12-25-shortcuts.md` first: much is known). Each answer with the sentence of Apple's documentation or the interface it
comes from, its address and date; "not found" where there is none; a guess is called a guess.

1. Can what follows the phrase in the same breath ("Siri, tell Freefall to turn on the lights in the hall") reach an intent as free text, in iOS 27 with the new Siri or without it? As far as we know the phrase of an App Shortcut may hold only an `AppEntity` or an `AppEnum`, and a `String` is asked for afterwards
   (`requestValueDialog`). Is there a schema for assistants in iOS 27 that takes a free sentence?
2. How long may an intent run before Siri gives up, and how does it say "I'm on it" and let the work go on behind (`supportedModes`, `LiveActivityIntent`, progress)?
3. In which languages and regions the new Siri of iOS 27 does this; Turkish in particular.
4. Is there any way in which an app may run an action (App Intent) of ANOTHER app: a public one; through the Shortcuts app; through the services that Xcode uses on a phone with Developer Mode (does Xcode 27 or `devicectl` run or test App Intents of an installed app)? This is only to be found out,
   nothing is built from it here.

## Part 2: the intent

- One new intent beside the two, with one text: what is to be done. Its phrases in Turkish and in English ("Siri, Freefall'a söyle", "Siri, tell Freefall", and whatever part 1 allows in one breath). Without a text it asks "Ne yapayım?" / "What should I do?".
- The text goes the way of a typed request (`Assistant.ask`), with the same questions before what cannot be undone and the same limits on a locked phone. Read how `Assistant` treats a request that comes on a locked phone (`isLocked`, `isHarmless`, `opensWhenAsked`) and make sure that Siri is no way around
  it: whoever holds the locked phone can speak to Siri, too. If the way of a typed request takes for granted that the phone is open, this one must not.
- What is answered within some seconds Siri says itself (a dialog as the result), and Freefall does not speak as well. What takes longer: Siri says that it is being done, and the island goes on as always.
- If a request is running already, nothing is started and Siri says so.
- Texts through `localized(…)`/`said(…)` and the catalogs, as the neighbours do it. Speech in the "sen" form in Turkish, short and plain.

Keep it small: no settings, no page, no entities.

## Proof

- What decides (is it allowed on a locked phone, is it an answer or is it on its way, is somebody busy) is a function that can be tested, with tests in `ios/Tests`. GitHub's check `app` builds the app and runs them.
- Say plainly what only a phone can show: that Siri knows the phrase, that it asks, that the work goes on behind, that a locked phone refuses.
