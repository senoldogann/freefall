# Task: Freefall for whoever cannot see the phone or cannot touch it well

Branch: `claude/without-eyes-or-hands`

## Why

An agent that operates an iPhone by voice is worth most to people who cannot see the screen or cannot press on it. Today nobody has checked whether they can use Freefall itself: `docs/proofs.md` says "Open: … VoiceOver" under L10. The first step is that nothing in the app stands in their way; the second that they hear
what others see in the island.

## Part 1: nothing in the way

- Look up what Apple asks for (VoiceOver, Voice Control, Switch Control, Dynamic Type up to the largest size, Reduce Motion, Increase Contrast, no information by colour alone) and how it is tested without a phone: `XCUIApplication.performAccessibilityAudit` in a UI test runs in a simulator. Write in the pull request
  what it finds today, page by page, before anything is changed.
- A UI test target of its own in `ios/project.yml`, run by GitHub's check `app` and by `tools/test-app.sh` if it takes less than a minute more; otherwise by a command of its own that `AGENTS.md` names. It opens the first page and every page of the settings, in English, at the usual and at the largest text size, and
  audits each. The app has to get to these pages without a Mac and without a phone: see how `ios/Tests` and `LooksShots` make their states, and `rehearse "page:…"`.
- Mend what it finds, smallest thing first: names of buttons that are only a sign, the order in which a page is read, what is read twice, touch areas under 44 points, text that is cut off at the largest size. The looks (`ios/Looks`) stay as they look; no design is changed.
- What VoiceOver should be told without being asked: that Freefall listens, that it works, that a question waits, and what came of it (`AccessibilityNotification.Announcement`), but only where Freefall does not say it aloud itself, or two voices speak at once. See what `Mouth` says and when.
- With VoiceOver on, tapping the dial and answering a question work with its gestures, and the magic tap (two fingers twice) begins to listen or stops.

## Part 2: hearing what others see

- One switch on the page of the voice, "Her adımı söyle" / "Say every step", off at first and on by itself for whoever has VoiceOver switched on: what stands in the island while Freefall works ("WhatsApp açılıyor", "Ayşe aranıyor") is also said, short, never two at once, and what is out of date is dropped instead of queued. What comes
  next is never held up by it: the work does not wait for the voice.
- Nothing else is new: no page, no mode. How a question is answered is not touched here (saying "yes" aloud instead of pressing is the owner's decision, and it is not made yet).

## Proof

- The audit, before and after, with numbers. The tests of `ios/Looks` and `ios/Tests` green, new texts in both languages.
- What decides what is said of the steps is a function with tests: two steps in half a second, a step while an answer is being said, a step after the end.
- Say plainly what only a phone and somebody who uses VoiceOver every day can show. Write the five minutes of trying that you would ask of such a person into the pull request.
