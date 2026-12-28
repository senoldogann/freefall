# English words in Turkish sentences

The question: "GitHub", "schedule" and other words of the trade, said in the middle of a Turkish sentence, are to be heard as what they are.
All of it measured on the Mac (macOS 26.6.2) on 2026-12-28 with the recognizer of the app (`DictationTranscriber`, tr-TR, progressiveShortDictation) and
four made voices (two of Apple, two of ours): 35 sentences with one of 30 words, as Turkish speakers say it, and 25 ordinary sentences with a word that sounds
like one of them. Clips, lists and programs: `~/Library/Caches/freefall/english-words`, not in the repository.

| What the recognizer is given | English word right, of 140 | the same, any reading | ordinary word right, of 100 |
|---|---|---|---|
| 75 names, none of the words (as today) | 30 | 35 | 90 |
| the 30 words among 100 names (`contextualStrings`) | 39 | 47 | 89 |
| a language model of our own with the words and how they are said | 65 | 71 | 86 |
| both | 67 | 74 | 86 |

- **The list of names is not enough.** It brought GitHub, frontend and backend, and nothing for schedule, commit, deploy or pull request.
- **A model of our own doubles what is heard rightly** (`SFCustomLanguageModelData`, `CustomPronunciation`, given to the transcriber as
  `ContentHint.customizedLanguage`). It took 1.3 s to prepare for 30 words without their sounds and weighs 8 MB. The sound has to be there for each word with its Turkish endings, too ("schedule'a"):
  in a try of 8 clips the words alone, or the words with their sound but without endings, changed nothing. The sounds of Turkish are supported (`supportedPhonemes`, 100 of them).
- **What it breaks is one word:** "komite" became "commit'e" in 4 of 8 clips. No other ordinary word was lost. So "commit" stays out, and whoever thinks mends it from the sense.
- **Still wrong with both:** build, bug, issue, meeting, database, review, deploy and pull request, in none of four voices, or nearly none. "Bir iş açtım" for "issue açtım" is good Turkish: only the
  sense can tell. "Pull request" had no sound of its own in the test, because it is two words.
- **It fails without a word.** If iOS's recognizer may not read the file, everything goes on as if there were no model. Only the log of the system tells: "Dynamic LM was not valid". On the Mac this
  happened in every folder of ours, also from an app in a sandbox. The numbers above are from a folder that the recognizer reads itself, and were made for the measurement only.

Not known: whether the recognizer of an iPhone may read the model of an app (try this first, everything depends on it), what the model costs in time when listening begins, and how the owner says these words:
made voices read what I wrote down as the sound, and that flatters the result.

## What follows from it

1. On the phone: one model with ten words, one sentence each, and a look at the system's log.
2. If it is read: the words he uses, each with its sound and endings, made while nobody waits. None that sounds like a common Turkish word.
3. If not: the list of names for the few it helps, and the rest from the sense by whoever thinks.

Sources: https://developer.apple.com/documentation/speech/sfcustomlanguagemodeldata , https://developer.apple.com/documentation/speech/dictationtranscriber/contenthint ,
the interface of Speech in the SDK, and the profile `com.apple.speech.localspeechrecognition.sb` of macOS.
