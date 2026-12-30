# Task: plain English requests are understood by the phone itself, as Turkish ones are

Branch: `claude/english-without-a-model`

## Why

"Saat kaç" is answered 0.3 s after the last word, because `ios/Reflex` understands it on the phone. "What time is it" goes to a model and takes 2 to 4 s. For everybody
who speaks English this is the largest gap. What the phone does with an order is there in English already (`ios/App/Hands.swift`, `Places.swift`, `Days.swift` answer in English); only the sentence
is not understood: `Assistant.order(for:)` in `ios/App/Assistant.swift` returns nil unless the language is Turkish.

## What to build

A second parser beside the Turkish one, in the same package, that returns the same `Order` (`ios/Reflex/Sources/Reflex/Order.swift`): files of its own, `English*.swift`, with one public type, for example
`EnglishReflex(calendar:).order(for:now:)`. `Assistant.order(for:)` asks the one that fits `Language.now`. The Turkish files stay as they are, to the letter: English grammar is another one, and a parser that
touches nothing of the Turkish one cannot break it. Share only what holds no Turkish (the `Order` model, arithmetic, conversions, `Silenced.choose`), and only where it can be used without changing it.

The rule of the Turkish parser is the rule here, too: **it accounts for every word.** A sentence that says anything it does not know, that is about two things, that is negated, corrected, conditional or
about somebody else, is left alone (nil), and a model gets it. Being left alone costs two seconds. A wrong order costs trust. So: zero wrong, and as many right as that allows.

In this order, and stop when the next one is not clean:

1. facts: time, date, battery, iOS version, free storage, how loud it is
2. timers ("set a timer for ten minutes", "five minute timer", "timer for an hour and a half"), and what silences them
3. alarms, once and coming back ("wake me at 7", "set an alarm for half past six tomorrow", "every weekday at 8"), with a name, which ones there are, silencing one, all or by name
4. reminders ("remind me to call the plumber tomorrow at 9 am"), appointments ("add dentist to my calendar on Friday at 3 pm"), agenda ("what's on my calendar tomorrow", "am I free on Friday" is a question about the agenda, too)
5. weather with a day and a place, nearest place ("where's the nearest pharmacy"; the closed list of kinds of place in English words that Apple's search understands), undo
6. sums, units and money, coin and dice, volume

Times in English: "7", "7:30", "7 pm", "7 p.m.", "19:30", "half past six", "quarter to eight", "noon", "midnight", "in 20 minutes", "in half an hour", "tomorrow", "tonight", "tomorrow morning", "on Friday", "next Friday"
(leave it alone, people mean two different days by it), "on the 3rd", "January 3rd", "3 January", "every day", "weekdays", "at the weekend", "every Monday and Thursday". What an hour without am or pm means is decided
exactly as the Turkish parser decides it for the same order (`Moment.swift`; for a reminder or an appointment that could be morning or evening it is left alone). Numbers in digits and in words. British and
American ways of saying it. What speech recognition writes: no capitals, no comma, "p.m." with points, "7 30", "what's" as "whats". Courtesies around it ("hey", "please", "can you", "could you", "I'd like you to", "for me", "thanks") say
nothing about what is wanted.

## Proof

- First the sentences, then the parser. Commit 1 is `ios/Reflex/Tests/ReflexTests/Resources/dev.en.tsv` in the form of `dev.tsv` (read the `README.md` beside it), written from the meaning of each `Order` before any code: at least 300 that are
  to be understood and 200 that only resemble one ("what time is the meeting", "remind Tom to call me", "don't set an alarm", "set an alarm and text Emma", "how do I set a timer"). If you can start subagents, let two of them write these, each knowing only the
  meanings and not the parser.
- `EnglishCorpusTests` beside `CorpusTests`: nothing misunderstood, and the number of those understood pinned. The Turkish tests (`dev.tsv`, `held.golden.tsv`) unchanged and green.
- The lead then asks it 180 sentences that you never see, written by others. A wrong order there sends the task back, so be careful rather than wide.
- To run Swift here, look for a toolchain for Ubuntu 24.04 (download.swift.org, or the `swift` image if there is Docker). `SecureRecords.swift` needs CryptoKit, which Linux does not have: test in a copy of the package without it and its test, never by changing
  the package. If no toolchain can be had, GitHub's check `packages` runs the tests.
- In the app: a test in `ios/Tests` that `order(for:)` takes the parser of the language, as far as that can be tested without the phone.
- Say how long one sentence takes, as far as you can measure it. The Turkish one takes under 1 ms, and it runs with every new word.
