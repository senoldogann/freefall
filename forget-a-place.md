# Task: a place that was saved can be seen and forgotten

Branch: `claude/forget-a-place`

## Why

Since #285 "burası evim" saves where he stands, on the phone only (`ios/App/Arrivals.swift`, `places.json`). Nothing shows him which places are kept, and nothing forgets one. Everything that is remembered about him can be seen and deleted by him (`PLAN.md`, M3), and where he lives is more private than most of it.

## What to build

1. The page "Hafıza" (`ios/App`, `ios/Looks/Sources/Looks/Pages`; see how it lists what is remembered and how a row is deleted there) shows the places in a group of their own, by name only ("Ev", "İş", his own word), with the sentence that where they are stays on this phone. No map, no address, no coordinates, also not for VoiceOver or in a picture for the studio. It is there
   without a Mac and without a line to one, because the places are the phone's own.
2. Deleting one forgets it at once: out of `places.json` (gone from the disk, not only from the list), out of what iOS watches (`CLMonitor`), with the sides and the arrivals that still wait to be told. If plans need this place, he is told how many before it is deleted, in the question that the page asks before any deletion; the plans stay in the list of plans and simply
   do not happen until the place is known again. Say in the pull request what the page of the plans shows for such a one, and let it say "Yeri bilinmiyor" / "Place unknown" if that is a line.
3. By voice: "ev konumumu unut", "forget where I live". The parser `ios/Reflex` understands the plain sentences without a model in both languages (many more ways to say it, and sentences that only sound like it: "evi unuttum", "forget my home address in the note"), and it asks once before it deletes. A model gets no line for it: it is
   told, as for everything else that is remembered, that he does that on the page "Hafıza" (`core/prompt.rs` says so already; look whether the sentence still fits).
4. "Her şeyi unut" on that page takes the places along, and says so.

## Proof

- What decides (which plans need this place, what is left in the file after it was deleted, what is no longer watched) as functions with tests in `ios/Tests`; the page in `ios/Looks` with its samples and tests as the other pages have them; the sentences in `ios/Reflex` with those that must not match. GitHub's checks `app` and `packages` run them.
- Say what only a phone can show.
