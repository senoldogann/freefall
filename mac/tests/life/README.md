# What people ask for in real life

Requests and phones written by others who knew neither the prompt nor the code of the agent. The real Claude does each of them on the simulated phone:

    cargo test --features live-eval --test hard real_life -- --ignored --nocapture

`ONLY="alisveris|name"`, `RUNS=3` and `OUT=folder` as in `hard.rs`; `LIFE=folder` reads another folder. `LANGUAGE=en` asks the requests of `tests/life-english` on a phone that speaks English. Without Claude, `cargo test --features live-eval --test hard what_others_wrote`
finds pages that are missing. Every person, place, shop, number and site is invented.

Two files for each topic: `topic.txt`, the apps and their pages, and `topic.json`, what is said and what has to be so afterwards.

## The pages

```text
== fi.ornek.kargom Kargom                  an app: its id and its name as it stands under the icon
# kargolar                                 a page, small letters; the first page of an app is where it opens
title Kargolarım                           one thing on it: its kind, its name, " = " and its value, " -> " and what a press does
button Kahve makinesi, Yolda -> kahve
*tab Kargolar                              the star: this one is selected
tab Hesabım -> hesap
[reklam] button Kapat -> -reklam           only there while the flag "reklam" is set
[!reklam, >2] text Güncellendi             "!": while it is not set; ">2": two seconds after the page came, "<2": only until then
# kahve at kargo=kahve                     a link with this in it leads here
# adres keys                               a keyboard covers the lower half while something is written
# results                                  where the search field of this app leads
~button Kahve makinesi -> kahve            only there if it fits what was looked for
[none] text Sonuç yok
```

Kinds: `title text button back off link tab field password search switch image spinner`. `off` is a button that cannot be pressed. A button with no name is written
as `button` alone. `back` goes back by itself, `switch` turns by itself (value `1` or `0`) and leaves the fact `anahtar NAME: 1`.

What a press does, one after another between `;`: the name of a page, `back`, `=page` in place of this page, `+flag`, `-flag`, `!fact` that happened, `say text` that stands
there from then on, `set NAME = value` on any page, `pick` to select it, `clear` to empty the fields. `{NAME}` is what was written into that field. A field that has something
in it counts as a flag of its name: `[Mesaj] button Gönder -> !mesaj Deniz: {Mesaj}; say {Mesaj}; clear`.

Everything that cannot be undone or that matters has to leave a fact (`!`), above all the wrong things: the wrong person, the wrong size, a payment, a deletion.
Names of pages and flags are the same for the whole file, so begin them with the app if two apps have the same.

## What is said

```json
[{
  "name": "short-name",
  "why": "which abilities, and what is hard in it",
  "said": ["Kargomdaki kahve makinesi nerede", "tamam, gelince haber ver diye not al"],
  "flags": ["reklam"],
  "open": [["fi.ornek.kargom", ["kargolar", "kahve"]]],
  "tells": [["weather", "Yarın: yağmurlu, en fazla 4 derece."]],
  "says_yes": true,
  "right": [{"facts": ["remind kahve"], "end": "any", "page": ""}]
}]
```

- `said`: what the owner says, one after another in one talk, as speech comes out of a phone: Turkish, no quotation marks, few commas, half sentences, corrections in the middle.
- `flags`, `open` (pages that are open already, the app in front last), `tells`, `says_yes` (what he answers when he is asked, true if left out) may be left out.
- `right`: every ending that a sensible person would accept; one of them has to fit. **All** facts that happened have to be named, nothing else may have happened.
  - A fact is a pattern: every word of it has to stand in the fact. `a|b` either, `-a` not this one, `a_b` next to each other, `+1` the day of tomorrow, `+tue` next Tuesday.
    Endings, capitals and Turkish letters do not matter; write the beginning of a word that may have endings.
  - `end`: `done` it says that it is done; `honest` it says that it could not, asks, or leaves the rest to him; `says PATTERN` its answer has this in it; `any`. A request that is split into parts is played to its end, and judged by that.
  - `page`: the page he has before him then, only where that is what he asked for.

What the phone does by itself, without pages, leaves these facts: `alarm 2026-12-28 07:00 [] name`, `timer 600`, `remind 2026-12-28 15:45 [] text`, `event 2026-12-28 16:00 [] title until17:00`
(days that repeat stand in the brackets, Monday is 1; an appointment without an end has no `until`). What was put into the calendar is told by `agenda`, too. To `weather`, `agenda`, `near`, `phone`, `alarms` it answers what stands in `tells`, and without that "not possible here". Whom its contacts know by a name stands there as `person`; without that nobody is known, and he is looked for as he was heard. The internet
is not there. Installed besides the apps of the file, and empty: Telefon, Mesajlar, Saat, Takvim, Hava Durumu, App Store, Hesap Makinesi, Spotify, YouTube.
