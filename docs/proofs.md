# What was proved

Every part of Freefall has a letter and a number, what has to be shown before it counts, and what was shown, with the date. A proof is made on the
owner's phone, not in a simulator and not in the head.

`[x]` is proved, `[~]` is being worked on or proved in part, `[ ]` is open, and `[-]` was dropped, with the reason. What is done now, and in which order, is in
[PLAN.md](../PLAN.md).

## 1 Foundation

- [x] F1 Read and press on the phone with nothing to see on its screen. Proof 2026-12-24: owner saw nothing.
- [x] F2 Work without a cable. Proof 2026-12-24: request over Wi-Fi finished in 1.9 s with the cable out.
- [~] F3 Come back by itself after sleep, leaving home and a Mac restart. Proof: phone asleep for 30 min, then Back Tap; the
      app is connected within 2 s of the first word. Found 2026-12-25 on the phone, after 28 and after 3.5 min of a locked screen:
      the app rang and nobody could come in, because iOS had taken its listening socket away and it did not notice (#19). Open:
      that fix on the phone, then the proof.
- [x] F4 Nothing irreversible without consent: rule plus second isolated Claude. Proof 2026-12-24: 33 of 33 cases right.
- [x] F5 Schedules, also on a locked phone. Proof 2026-12-24: woke, unlocked, did it, spoke, locked again. Failed once on 2026-12-27: the passcode
      page did not come, because the Mac pressed exactly two keys and iOS lost some of them. It takes two to five; since #89 it presses until the page is
      there. Proof the same day: a planned job after 47 min of a locked phone, open after 7.8 s and done 8.9 s later. It takes 3.6 s instead of 6.4 to 12.4 since 2026-12-31, six of six: all keys come from one keyboard. Before that it failed once more that night.
- [x] F6 Double Back Tap starts listening behind any app. Proof 2026-12-24: confirmed by the owner.
- [x] F7 Work away from home. Lockdown refuses whoever comes through a VPN, RemotePairing does not: the Mac was introduced to
      the phone once (`freefall install`, nothing to see on the phone) and comes through the owner's Tailscale network, at home,
      too, so that the tunnel is open when he leaves. Proof 2026-12-25: connected in 0.7 s, the regression set 4 of 4 right in
      0.16 to 1.34 s, not slower than in the home network. Proof 2026-12-25, in the owner's own use: the tunnel opened at home
      went along to mobile data and was still open 84 min later; seven requests over it, 0.3 to 9.5 s, one of 26 s because
      of a hang that #2 ends. iOS opens this door only while the phone is on some Wi-Fi, so a tunnel that is lost outside stays
      lost until then.

- [ ] F8 iOS 27.3.1. The phone runs a beta that expires in January.
      The owner updates it before 12 January, with beta updates off and a backup made; every proof above is from the beta. Then
      the regression set, F2, F5, F6, F7, V2 and B5 again, and the build written next to them. If Xcode's developer image is
      gone afterwards, the service has Xcode bring it back by itself. Proof: all of it on the new build.

- [x] F9 A new version reaches phone and Mac while the phone is away: `tools/deliver.sh`, over Tailscale, as soon as the phone is on some
      Wi-Fi (#31). Proof 2026-12-25: seven times into another Wi-Fi, the app answered afterwards; both parts in 53 s
      since the app is 47 instead of 62 MB (#48). If the phone leaves the Wi-Fi meanwhile, the Mac gets in again only at the next one.
      The Mac goes first since 2026-12-27 (#88), so a phone that leaves does not end up newer than the Mac: 35 s for both.

## 2 Speed

- [x] S1 Reflex: plain Turkish requests are understood on the phone without a model. Proof 2026-12-24: 900 unseen sentences,
      1 misunderstanding, fixed; under 1 ms.
- [x] S2 Hands: alarm, timer, reminder, appointment, agenda and facts without the screen. Proof 2026-12-24: 10 to 70 ms each
      instead of 10 to 15 s; every test entry taken back.
- [~] S3 Weather without the screen (WeatherKit). Open: Apple still refuses the token (WDSJWTAuthenticator error 2). Until it
      does not, the refusal is remembered for the day and the weather comes from Apple's app, 2.4 s after the last word.
- [x] S4 Claude hands such work to the phone as orders. Proof 2026-12-25: two sentences the reflex left alone, right after
      one thought, 0.5 and 1.1 s.
- [x] S5 No waiting for silence, search inside any app in one line, links. Proof 2026-12-25: App Store page 25.7 to 1.3 s,
      nearest pharmacy 18.4 to 3.8 s, a city in Weather 13.6 to 3.4 s.
- [x] S6 Habits: what was done once runs without a model the next time, also with other names in it. Proof 2026-12-25: twelve
      known requests with other names in them, no thought, 0.25 to 3.4 s, all in the right place; a habit broken on purpose
      handed over to Claude, was learned anew and took 0.25 s the next time; the teacher 9 of 10 right (tests/teacher.rs).
- [x] S8 A guess that turned out wrong costs nothing. Proof 2026-12-25: interrupted, Claude is ready again after 0.04 s instead
      of 1.4 s; what the app says while a screen is read for a guess is heard at once, before it waited up to 2.6 s.
      The speech model needs no warming up: the first word came 0.75 to 0.85 s after opening, cold and warm.
- [x] S10 The end of a sentence is heard in the voice, not in the words, which come a fifth of a second later; a known way does
      not look at the page it leaves. Proof 2026-12-25, with a voice instead of typed words: from the last word of "saat kaç"
      to the effect 0.34 s instead of 0.68 s, first step in the App Store 0.05 to 0.12 s instead of 1.0 s.
- [-] S11 App Store pages open directly by the number Apple's public search gives. Measured 2026-12-25: 0.56 instead of 1.9 s,
      but in one app only, for a question to a server outside (0.24 to 0.65 s) and one more kind of line. Not worth it.
- [~] S12 Names are heard right: the recognizer is told the names of the apps and people it may meet
      (`AnalysisContext.contextualStrings`), first those from memory, 100 at most. Proof: 30 sentences with names, before and
      after. Measured on the Mac 2026-12-25 with seven voices: 165 instead of 117 of 294 names right, ordinary sentences the
      same, nothing slower. Open: the same on the phone with the owner's voice.
- [x] S7 The pause after the last word is short whenever the request is already understood, for habits too. Proof 2026-12-25:
      0.44 to 0.52 s instead of 1.1 to 1.2 s, three requests on the phone.
- [x] S9 Nothing is asked of the phone while the owner waits that could be known before, such as whether it is locked. Proof
      2026-12-25: the phone tells of its locking after 1.4 s by itself; a known Settings page opens in 0.05 to 0.17 s, and in
      1.7 s when Settings was not running.
- [x] S13 No reading hangs on an app that is just leaving. Going home took 10.5 s once, because iOS put the app to sleep in the
      middle of an answer. Proof 2026-12-25: six times home from half-loaded pages, 0.8 to 2.0 s.

- [x] S14 Alarms and timers that Freefall set can be asked for, taken away by time or by name, and brought back; the app Saat
      does not show them. Proof 2026-12-25: thirteen sentences on the phone without a model, 0.5 to 19 ms each.
- [x] S15 Freefall is not faster than iOS allows. A page somebody wrote on is given 750 ms to leave, or the next note takes no
      text; a screen reader that waits for an app iOS has put to sleep is replaced. Proof 2026-12-25: eight notes in a row, 2.1 s
      each, before every second one failed after 8 s; the forced hang took 1.7 instead of 17 s
      (research_notes/2026-12-25-too-fast.md).
- [x] S16 Whether something was written or deleted is looked for with the app's own search. Proof 2026-12-25: 2 to 5 s without a
      thought, before 9 to 12 s with one. Several things of one list are chosen and deleted together: four notes in 11 instead
      of 68 s.
- [~] S17 The 10x hunt of 2026-12-25: what was slow, what was no win and which traps there are is in
      `research_notes/2026-12-25-10x-hunt.md`, the rank of the wins is issue #7. Every win is a pull request of its own that waits for
      the owner. Proof on the phone, all of them together against the version before, 12 requests each: no request hung instead of
      two (17.5 and 10.1 s), median 0.28 instead of 0.75 s; the first real sound after a press 0.61 instead of 1.16 s; processor time
      of the waiting app 34 instead of 1,264 ms in 8 s. All of them are merged. Open: #2, #3, #16, #19, #22, #23 and #26 on the phone,
      then the regression set.
- [~] S18 The phone comes to rest while nobody needs Freefall. iOS's services test our open connections every 1.1 s, day and
      night. Proof: the phone's mean power with a dark screen and off the charger, with and without the service, five minutes each in
      turns; if there is a difference, the same again after the change, and a request after an hour of rest as fast as before.
      Measured 2026-12-25: 245 and 225 mW without the service, 389 and 450 mW with it, 1.8 times as much. Over
      mobile data 4 MB an hour with nobody touching the phone, and up to 2.5 MB a minute while apps change, because every change
      asks for the list of all that runs (80 KB). Built 2026-12-25: a phone that was locked for a minute is let go and rings when it is
      opened, and the way to it is kept until it has gone by itself (#34); iOS closes none for being idle
      (research_notes/2026-12-25-tunnel-life.md). On the phone 2026-12-25: let go after 60 s of a locked screen, 9 KB a minute while it
      rests instead of about 70, back 0.8 s after the ring. Open: the mean power, and a request after an hour of rest.
- [~] S19 Away from home it is as fast as the network allows. In the owner's own use on 2026-12-25 one request over mobile data took 88 s:
      36 s for 25 thoughts, 52 s for reading pages, each in five to nine round trips. A page is read again in three now, and a change of
      the app costs less than 1 KB instead of 80 (#30); the log tells the time of every step (#35). The phone sends large pieces and gets
      half as many packets (#44): large answers 15 % faster over a Wi-Fi in another house. Since #49 the page is read while he speaks.
      Proof: the same requests outside, before and after. Open: over mobile data, and #49.
- [~] S20 What is longer than a screen is read with one line instead of a thought for every screen. On the Mac 2026-12-25, the real Claude
      on a simulated phone: a chat of 60 messages 4 instead of 7 thoughts, a long web page 2 instead of 4 to 7 (#38). Open: on the phone.
- [x] S21 An app is read and pressed while it is still coming to the front: it answers 0.2 to 0.6 s after it was asked for, and iOS says only
      0.4 to 0.7 s later that it is in front (twelve apps, none hung). A finger, the keyboard and pictures still wait. Proof 2026-12-26, on
      the phone at home: a tab in Saat 0.82 instead of 1.7 s, and 0.52 s through the phone's own tunnel.
- [~] S22 A learned request is known in other words, too: Sonnet thinks of them while nobody waits, `core/rephrase.rs` keeps what means the same
      for certain. With the real Claude 2026-12-26: 24 to 28 of 30 everyday variations instead of 1, none of 22 other requests taken for one of
      them. Proof on the phone the same day: "App Store'dan Duolingo sayfasını göster", never said before, 1.6 s without a thought. Open: a
      week of the owner's own use, `from=` in the log tells how each request was known. Why no extra decision model:
      `research_notes/2026-12-26-decisions.md`.
- [~] S23 A long answer from the internet is written once. "Araştır ve özetle", "açıkla" and "karşılaştır" were written by the model that reads the pages and then once more by the one that asked: 22.4 s in his own
      use on 2026-12-30, 17.7 to 23.4 s with made-up questions. The query asks for the form he is to get it in now, and what comes in it is the answer: 8.6 to 10.3 s, six of six, and the short
      questions as before (28, 4.3 s in the median; `research_notes/2026-12-26-web.md`). A table from the internet keeps its rows. Open: on the phone.
- [~] S24 Research begins while he is still silent. Whoever says "araştır" wants the internet, whatever it is about: the search starts beside the thought, and Claude takes his words as they are (10 of 10, before 2 of 5).
      Such a question took 12.2 s in his own use on 2026-12-31 and should take some 8. Open: `searched ahead` in the log.

## 3 Buttons

- [~] T1 Camera Control makes Freefall listen. iOS brings the app to the front for it and ends it after 10 s without a camera
      picture, so it starts listening and the Mac brings the app from before back at once. Proof: press on the owner's phone
      in another app, unlocked and locked; the other app is back within a second and the sentence was heard to the end.
      Pressed by the owner on 2026-12-25, over mobile data: the app from before was back 0.98 s after Freefall, 1.86 s after the
      press, and the sentence was carried out. Open: the same on a locked phone. And on mobile data the phone brings back the app
      it read last, which is the wrong one if the owner has gone to another since (Codex on #56).
- [~] T2 Action button, Control Center and lock screen control make it listen, also locked. Proof: each pressed once.
      Set up on the phone 2026-12-26 in all three places. Control Center listens with no app opened, and so does the Action button when the
      engine holds it for 0.85 s. Open: a real finger, the lock screen, and a locked phone; what that does for whoever presses is B6.
- [~] T3 Side button instead of Siri. Apple allows it in Japan only and closed the request for the EU in November 2026
      (research_notes/2026-12-25-triggers.md). Proof: one development build with the capability, to see whether the switch
      appears here; if not, dropped. Open: that build, `tools/build-app.sh Debug side-button.yml`.

## 4 Look

- [~] L1 Theme engine: colour, type, shape, motion and layout of the app come from one theme value, shared with the widgets.
      Proof: switching live, dark and light, largest text size, Reduce Motion, no clipped text on screenshots. Built 2026-12-25
      as `ios/Looks`, today's design is its first look; tests and pictures of every state on the Mac. The first picture after
      a start comes as fast as before (146 instead of 160 ms on the Mac). Open: the proof on the phone.
- [x] L7 The first page fits a smaller iPhone, too: on one 402 points wide the button for the permissions lay under the bar in three
      looks, by 22 to 26 points. Proof 2026-12-25: tests lay every look out on both sizes, and pictures of all of them were looked at.
- [~] L2 At least six themes that differ in layout and motion, not only in colour, each with its own app icon. Needs L1.
      Proof: screenshots of every state of every theme; icon changes on the home screen. Built 2026-12-25: Altimetre, Gece Uçuşu,
      Nokta, Afiş, Mürekkep and Damla, all of them drawn in every state, light, dark and with the largest text on the Mac; five
      seen on the phone. Open: Damla on the phone, and the icon on the home screen.
- [~] L3 One bold icon set of our own (SVG) used everywhere. Needs L1. Proof: no icon left from another set. Built 2026-12-25:
      52 signs, solid or in lines, whichever the look names. Open: whether the island on the phone draws them.
- [~] L4 Font family and size can be chosen. Needs L1. Proof: Turkish letters complete in every family, all sizes readable.
      Built 2026-12-25: four families of iOS and seven bundled ones, letters complete by test. Open: all of it on the phone.
- [~] L8 Twenty-five more looks after concepts that the owner has approved, each with its own arrangement, island and icon. The first round
      was turned down, because all of them came from one template; it lies on `cursor/looks-2027-collection-2fb0`, and nothing of it goes to
      `main` without the owner's word (#40 did by mistake, #48 took it out again). Proof: pictures next to the concepts, shown in the
      conversation, and his yes.
- [ ] L5 A Dynamic Island that looks expensive, following the theme. Needs L1. Proof: pictures of every state on the phone.
      That iOS lets it change while the app works behind others was read in the phone's own log on 2026-12-25: 19 of 19 changes
      allowed, for spoken and typed requests. Tried 2026-12-26 (`feat/island`, research_notes/2026-12-26-island.md there): opened with an option
      that ActivityKit does not declare, it stays open over other apps, through touches and changes of the app, and its words change twice
      a second. Three proposals are drawn; the owner chooses. Open: the button on the right without a visit of the app.
- [~] L10 The first page without the list of recent things, which gets a page of its own, and long answers that can be read. Built
      2026-12-26 after the pictures the owner chose (B with C): of a long answer the first page shows its first sentence, unfolded it
      stands there row by row, times on the left and distances on the right, in the same words that are spoken, a
      row in full or not at all; "Geçmiş" has every request by day. On the Mac 37 kinds of answers without a word lost, all 31 looks on both sizes of iPhone. Open: on the phone,
      above all the pull, scrolling through a long list, "Sesli oku" while a report or a job comes in, and VoiceOver.
- [~] L9 The pages of the settings and the choice of a look, simpler and drawn on the Mac like the first page. Being built on
      `feat/app-pages`. Proof: seen on the phone, nothing of the old pages lost.
- [ ] L6 Fresh eyes on all of it, two rounds at most. Needs L2 to L5.

## 5 Voice

- [~] V1 Compare free Turkish voices with the same sentences and let the owner choose. Five of Pocket TTS Turkish are on the
      phone; dictation understood every one of 24 typical answers (3.5 to 4.9 % other words, nearly all of them "14:00'e" for
      "on dörde"). Open: heard and chosen by the owner in the settings, until then it is "Ela".
- [x] V2 The chosen voice speaks on the phone, first sound within 150 ms, also behind other apps. Proof 2026-12-25: 42 to 75 ms
      in 20 answers, 68 ms after 26 s of work behind other apps, 11 s of speech made in 0.95 s; what the phone said, written
      down by dictation, is what it was to say. Speaking again during an answer keeps the microphone (5 of 5).
- [~] V4 The talk goes on. After every request that was spoken he is listened to for half a minute more, also after one that failed and after a job of several parts, and the last six things of half an
      hour go along with what he says next: what the phone answered by itself, what failed and why, what a job came to. It ends at once when a video begins, the phone is locked, a call comes in or he says
      thanks. The microphone cannot be opened again behind another app, so it stays open for up to five minutes of work. Since 29 December the owner had gone on speaking in 10 of the 28 times it listened on
      for five seconds. With the real Claude, 2026-12-31, on 64 talks of three to six exchanges that somebody wrote without knowing what the model is told: about the last thing 16 of 16, about an earlier one
      14 of 16, about something else 16 of 16, and none of the 16 remarks to other people was acted upon. On the phone, silently, 2026-12-31:
      thirteen talks, 33 sentences, a voice's in the place of his. The first round found three wrong of fourteen, and once they were mended the others were right: an alarm moved without naming it and taken back,
      the time in New York, the way to the second of three places, sums that go on from one another. A remark to his mother was left alone and cost nothing of the half minute. "Dur" is written down after 0.5 instead
      of 5.8 s. Open: his own voice in a loud room, an evening with a television, AirPods put in and taken out in the middle, a call that comes in.
- [ ] V3 Foreign names sound right. 28 names were found by letting dictation judge several spellings each; "Claude", "Gemini",
      "Reddit" and "Teams" were not recognised in any. Proof: heard by the owner.

## 6 Brain and permission

- [x] B0 Nothing irreversible happens twice, and the agent cannot answer its own questions. The risk is recorded before the
      press; an order to the app has a number and is done once however often it is sent; nothing is pressed inside Freefall
      or on its page in Settings; a control without a name means what its page is about. Proof 2026-12-25: unit tests; on the
      phone an answer was lost on purpose, the Mac asked again, the appointment was there once.
- [x] B1 Settings live in the app and reach the Mac at once. Proof 2026-12-25: the mode changed on the phone was in the service's
      log within a second, and back.
- [~] B2 Provider: Claude subscription (default), others behind the same interface: Claude, OpenAI, Gemini, OpenRouter and xAI
      with a key, Ollama on the Mac. Needs B1. Proof 2026-12-25, from the page "Beyin" on the phone: Sonnet examined, 7 of 7 right,
      first line after 1.06 s; a small model of Ollama's examined (1 of 7), let think and sent back again; a wrong key refused with
      the reason. Open: a paid provider with a key of the owner's, the same ten tasks with it. The first try on 2026-12-25 stayed
      silent for 25 s; since then a key for Claude is tried before it is kept, and the reason comes after seconds (#24).
- [x] B4 Says in time that the sign-in on the Mac is about to end (this one ends on 2027-01-03) or that a limit is reached,
      and until when; if Claude were to be paid for beyond the plan, nothing is asked any more. Proof 2026-12-25: shown on the
      phone for an invented sign-in with five days left; limits by unit tests with what Claude Code 2.1.358 sends.
- [~] B3 Permission: always ask, smart, full. Needs B1. Proof 2026-12-25: 55 of 55 cases judged as expected, no step without a
      question where a person would ask, in no mode; the owner is asked in 20, 10 and 2 of them. The page "Ne kadar sorayım?"
      and the reminder on the first page are there. Open: the owner's face for full trust, and one real message in each mode.
- [~] B6 A locked phone obeys only its owner. Whoever holds it can press a button and speak, and the Mac knows the passcode: so a
      spoken request does not open it, unless the owner allows that with his face; locked, there are only alarms, timers,
      reminders, the time and the weather. What he planned himself still opens it. Open, with the locked phone in hand: "WhatsApp'ı
      aç" is refused, "beş dakikalık sayaç kur" works.
- [x] B5 Passwords, card numbers, IBANs and one-time codes are hidden before a screen goes to the model; codes stay readable
      only if the owner asks for one. Proof 2026-12-25: an invented page in Safari on the phone with a password field, a
      password shown in clear, a card, an IBAN in three pieces and a code; the reading that Claude gets had none of them. The
      app Parolalar is closed to the agent altogether, and the button "Sürdür" of the sign-in sheets asks first (unit tests).

## 7 Memory

- [~] M1 Remembers facts and wishes of the owner and uses them. Proof: told once, used in another conversation days later in
      a test with 40 facts, with contradictions and outdated ones. 2026-12-25, without the phone: the real Claude remembered
      the right things from 69 of 69 invented conversations, 17 of them with something private or planted in them, and used
      them in 14 to 15 of 15 requests (tests/memory.rs). What he tells wins over older habits, and a habit made because of one
      person is hers alone (tests/teacher.rs). 2027-01-02, the same way: found also by 35 to 37 of 40 requests that say it in other words, 8 before. Open: on the phone.
- [~] M2 Learns how the phone is used, on the owner's devices only. Proof: a week's summary the owner recognises. Open: whether
      iOS 27.2 tells every change of the app in front (SubstantialTransition), then a week of use.
- [~] M3 The owner sees, corrects and deletes everything that is remembered. Needs M1. Proof: deleted means gone from disk.
      2026-12-25: proved for the Mac's files in unit tests, also for names and quotes behind other facts. Open: on the phone,
      with a search through every file.

## 8 Long and dependent jobs

- [x] J1 A job is split into parts with needs and a proof each; a part starts only when what it needs is proved. On the Mac
      2026-12-25: the real Claude cut 83 of 83 requests rightly and did all 13 jobs on a phone that a test plays
      (`mac/tests/jobs.rs`); plain requests wait no longer than before (1.07 and 1.08 s to the first line, 24 each). Proof on the
      phone 2026-12-25: ten jobs across two or three apps each, such as calendar, alarm and note or a note that becomes four
      reminders, all parts right, 6 to 26 s; one of them took 90 s, for a reason that is gone (S15).
- [~] J2 A job survives a broken connection, a restart and an hour of work, and does nothing twice. Needs J1. On the Mac
      2026-12-25: 1273 runs, each with something breaking at another moment: nothing twice, 1255 whole, and the others say
      what is not certain. Open, on the phone: the service killed and the network cut in the middle of a job, and an hour of
      work, counting how often the screen reader had to be ended.
- [~] J3 Hands over to the owner where only he can go on, and continues afterwards. Needs J1. Open, on the phone: a real
      sign-in, a question answered an hour later, the island during minutes of work, and whether music stays quiet all that
      time.

## 9 Passwords and accounts

- [ ] P1 Logs in with the iPhone's own Passwords; no password reaches Claude, a log or the Mac. Proof: a login on a test site
      with the complete traffic searched for the password.
- [ ] P2 Opens an account at the owner's request with a strong password that iOS makes and keeps. CAPTCHAs, terms and
      identity checks stay with the owner. Needs P1, J3.
- [~] P3 A vault inside Freefall: logins, cards and the owner's own data, opened by his face, on the phone only. Claude and the Mac hear
      the name of an entry and never what is in it; the engine writes it into the field, and paying always asks. What is in Passwords comes
      in by Apple's credential exchange, once, by his hand (research_notes/2026-12-25-passwords.md). First the pages as pictures and a
      review of the design by two others. His yes to the pages: 2026-12-27.
      Built 2026-12-29, much smaller, because the agent runs in the app: logins and his own data, filled by the line `fill`, his face for each request and place, nothing for a Mac.
      Proof, on the phone, with invented entries: a login in Safari and one in an app, both refused in another place and on a locked phone, and the values searched for in the log.
      How Safari tells its address was measured in a simulator only (research_notes/2026-12-29-safari-address.md); where it does otherwise nothing is filled. No cards, import, plans or backup yet.

## 10 Without the Mac

- [~] N1 The phone reads and presses by itself, through the tunnel of the app, wherever it is, and the Mac only thinks
      (research_notes/2026-12-26-own-way.md). Tried on the phone 2026-12-26 with a trial app, on mobile data: in after 290 ms with airplane mode
      on, still open 7.5 min later after mobile data, other apps, a locked phone and 84 s of airplane mode; a page in 62 ms. Built into
      Freefall the same day, with the owner's private network in the same tunnel. Proof: ten requests on mobile data in the median as fast
      as on Wi-Fi (on 2026-12-25 7.9 against 1.1 s), a tap in every app of the test list, and a whole day without going in again. Proof
      2026-12-26 of the first: twice ten of ten done, 0.1 to 6.6 s, 0.7 and 0.8 s in the median. In between the owner's own try failed, because
      iOS ended the tunnel for its memory; since the fix it held while 190 MB came in, and two spoken requests were done, 5.4 and 2.9 s. At home by the same way
      2026-12-26: a request with a picture 6.0 s, a reminder and a rating from the App Store in one sentence 5.5 s, both right.
      Open: the other apps, the day, what it draws, a request after hours of a locked phone, a phone that was locked a second ago (refused), and jobs of several parts outside: they go on only
      while the Mac's own way from home is still open.
- [~] N2 A brain that needs no Mac. Needs N1, B2. Built 2026-12-25 on the same branch: Claude asked directly with a key, through
      Anthropic's own library; tried against a made-up server, and with a key that does not exist (refused after 0.4 s).

- [ ] N3 Hands without a screen: an automation of iOS 27.2 runs a shortcut when our app sends itself a silent notification, and the
      shortcut can turn every switch, tell what is on the screen and ask Apple's larger model for free
      (research_notes/2026-12-25-shortcuts.md). Proof: the five steps written there. Waits for the owner's word on the app Kestirmeler.

## 11 Finish

- [ ] R1 `docs/architecture.md` describes what is there now, a notice names whose work is used.
- [x] R2 Every finding of the reviews of 2026-12-24 and 2026-12-25 answered with evidence, one by one:
      `research_notes/2026-12-25-reviews.md`. Still open of them: a second place for the history (R4) and a rule for what is
      written after a login (P1).
- [x] R6 Every point of the audit of 2026-12-25 checked and answered (`research_notes/2026-12-25-audit.md`): the app no longer ends
      where there is no sound, the service no longer ends without Claude, and GitHub can check everything that needs no phone.
- [ ] R3 Clean up: test models, simulator, old runner app on the phone, prototype.
- [ ] R4 A private backup of the repository, if the owner wants it.
- [ ] R5 Release build of the app without the rehearsal door.

## 12 Everything the phone can do

Every ability is one file in `mac/src/abilities`, so one is added or taken out without touching anything else.

- [~] A1 Closing apps, all, some or all but some, in the app switcher as the owner would; locking, screenshots, sound,
      brightness, music, dark appearance, Control Center, notifications, copying, removing an app, starting the phone anew. 65
      sentences need no thought, and Claude chose the right one for 14 of 14 others in 0.65 to 1.1 s (tests/planner.rs). iOS 27.2's
      own code closes a card for whoever scrolls it down (SpringBoard.axbundle), and others opened the app switcher with one key
      (github.com/ipbtools/ipb). Proof, on the phone: each of them once; all apps closed within 4 s. On the phone 2026-12-25: a named app
      closed in 2.5 s, locked in 0.96, the torch 1.8 to 2.1, brightness and volume to the exact value (0.7 s and 23 ms), home 0.06 to 0.15,
      Control Center and the notifications opened and read (#41, #42, #45). Open: all apps at once, screenshot, music, starting anew.
- [~] A2 The home screen is sorted into folders by category, and can be as it was. On the Mac 2026-12-25: Claude put 57 apps into 8
      folders in one line, none forgotten, 2.9 s. Proof, on the phone, with the owner's word: sorted, looked at, undone. Open: gaps
      between icons and hidden pages are not told by iOS, so they do not come back.
- [~] A3 Every page of the settings by its name, the usual switches and the notifications of any app, without a thought from the first
      time (#36). On the Mac 2026-12-25: 103 sentences known, 62 that only sound like it left to Claude, and Claude itself chose them in
      free sentences. The links are iOS 27.2's own. Proof, on the phone: every page opened and its title compared, every switch turned and
      turned back, within 1.5 s. On the phone 2026-12-25: 95 pages opened and compared, those that led elsewhere mended or taken out, 0.18
      to 0.26 s each; low power 1.4 s, automatic brightness 2.0 s. Open: the other switches, "Hücresel Veri", notifications of an app.
- [x] A4 The size of the letters, no colours, less motion, less transparency, more contrast, at once in every app (#37). Proof
      2026-12-25, on the phone: each once, and back; larger letters 0.58 s, smaller ones 0.29, dark appearance 0.23.
- [~] A5 Sums, units, money and how many days are left are answered by the phone itself, in half a millisecond and without a Mac. On the
      Mac 2026-12-25: 75 sentences right, 21 that only sound like one left alone (#49). Proof: ten of them on the phone, spoken.
- [~] A6 Hands by voice: "geri dön", "aşağı kaydır", "en başa dön", and whatever stands on the page and is called by its name, pressed
      without a thought and under the same rules as any other step (#49). Proof, on the phone: ten times in three apps, within 0.5 s of the
      last word.

## 13 Hard tasks

What others cannot do: whole exams, purchases under conditions, long books, long forms (`benchmark/README.md`). "Browser phone" is the same agent on a phone made of a browser: that finds mistakes and proves nothing about an iPhone.

- [x] H1 A whole exam on a page that nobody made for it. Proof 2026-12-30, on the iPhone, in Safari: the official practice theory test for car drivers of the United Kingdom, 50 of 50, pass, 143 s, 62 thoughts, no question. Again on 2026-12-31: 50 of 50, 134.9 s, 56 thoughts, 74 s of it thinking.
- [~] H2 The benchmark. Browser phone, 2026-12-30, Claude Sonnet, the last run of each: 40 of 40 on pages of our own, 15 of 15 on public ones, after what failed at first was mended. On the iPhone, 2026-12-31: fourteen of the sixteen on public pages, thirteen right in every point and one without a link that was asked for, 13 to 149 s (`benchmark/README.md`). Open there: the two orders, with the
      owner's own yes, and the pages of our own; the ten that are kept back; the same for Siri and one other agent.
- [~] H3 An account number is put where it belongs, and no model sees it (#302). Browser phone, 2026-12-30: two applications right in 15 of 15 and 13 of 13 points, one question each, which names the number by its last digits, where it was read and where it goes. Open: on the phone.
- [~] H4 One purchase is one question, and its card names the shop as the browser does (#303). In the practice shop on the open web, 2026-12-30, one card for paying instead of three. Consent with the real judge 57 of 57. Open: on the phone.
- [x] H5 A document without text, read in one go (#297). Browser phone, 2026-12-30: ten scanned sheets in three thoughts and 41 s, 8 of 8 points. Proof 2026-12-31, on the iPhone, in Safari: a booklet of arithmetic as a PDF (`benchmark/others.json`, P13),
      seventeen sheets, 36 of 36 questions right with the page of each and four workings, 48.7 s; 35.0 s, and as right, since the finger goes further between two pictures and twenty are taken in one go.
- [~] H6 How a request was done, as a picture that can be shown to others (#301, #304). On ten real runs of the benchmark in both languages, 2026-12-30, Claude Sonnet named the moments, mostly in 2 to 9 s, and another model compared them with the record: of 116
      lines 114 were true, one was wrong in a detail and one could not be judged. Numbers of cards, accounts, orders and telephones are taken out by code. The page was drawn in a simulator from three of these runs. Open: on the phone.
- [~] H7 Long plans over the iPhone's own apps: read in Notes, Calendar and Reminders, worked out, and put in as appointments and reminders. Ten tasks by somebody who did not know the code (`benchmark/phone-tasks.json`). Simulated phone, 2026-12-30: 20 of 20 right,
      4 to 15 thoughts, 18 s in the median, since such a plan is no longer cut into parts (before that 42 to 107 s, and one failed because of it). The app tells whoever thinks of every appointment of a day and when it ends. Open: on the phone.
- [~] H8 A form is not given up because of its boxes and its errors. In every Turkish shop a box says that the terms of sale were read; beside a sum or a day it was taken for a confirmation and refused. And "send again" after a server that did not answer was refused as a second message.
      Consent with the real judge, 2026-12-30: boxes of terms harmless and boxes for advertising or passing on data refused in nine runs of nine. An order in the practice shop, terms ticked: 52 s, one question. Open: on the phone, in a real shop with the owner's own yes.
- [~] H9 What the app took back is not told as done. An appointment was to be moved to the first hour of the afternoon; that hour was just given to somebody else, and he was
      asked about the next one. His yes began the part anew, the page still had the new hour on it, only chosen, and he heard "tamam" though nothing was moved: once in 23
      runs. A press that the app itself says did not work is struck from the book now, so it is taken again after his yes. A test plays that very evening; simulated phone,
      2026-12-30: 12 of 12, forty pairs of faults for every job as before. Open: on the phone.
- [~] H10 What was read further up or down on a long page is not looked for by scrolling. In an exam of forty questions 80 presses took 60 of 112 s. The phone brings back what it knows by
      itself: on the owner's iPhone, 2026-12-30, it stood on the screen after 0.06 to 0.16 s in Safari and after 0.06 to 0.43 s in Settings, where one screen of scrolling takes 0.7 to 1.5 s. And the
      long wait after a choice is kept for what cannot be undone; a clock on the page no longer counts as a page that slides away. The 102 lines of that exam, played again without a model on the phone made
      of a browser: 58 s before, 21 s after. Open: the same exam on the iPhone. There reading a long page took 8 s for each `read down`, which H15 has ended.
- [~] H11 A request that comes to one message, booking or order is done in one go, whatever it needs of other apps. Until 2026-12-30 it was cut into parts as soon as one app needed what another one
      shows, and each part began a new talk. Twelve hard requests in English by somebody who did not know the code (`mac/tests/life-english`), simulated phone, 2026-12-30: 28 and 41 s in the middle with
      parts, on the Mac's agent and on the phone's, and 10 of 12 right on each; 17 and 21 s in one go, 12 of 12. The requests that are still cut, for several people or with several steps for good, 13 of 13 twice.
      And whether to do something again is asked once: a proof that no page ever shows had him asked six times. Open: on the phone.
- [~] H12 A headline and the name of a thing in a shop are pressed. On the web they are headings and links in one, and so is a question of a FAQ with its button. They were told as the title of a page, on which a
      press is passed over: it was said to be done and was not, so the agent looked for another way with pictures, touches and once a wrong icon. On the browser phone with the real Claude, 2026-12-31, twice each: a shopping plan
      122 and 113 s instead of 153 and 171, a purchase 69 and 57 instead of 78 and 87, all right. Open: on the phone.
- [~] H13 Tomorrow begins with the morning. "Yarın sekize alarm kur" at twenty to one in the night was set for a day later, and nothing would have rung that morning. Until four in the morning the parser, Claude and the
      exams mean the day that has begun, and the answer says "bugün". 15 of 15 requests at one in the night, 2026-12-31. Open: on the phone.
- [~] H14 Thirty patterns of real web pages, by somebody who does not know how pages are read here, each done by the names a person hears (`patterns_of_real_pages_are_done_by_their_names`, no model, 20 s). 24 worked at
      first; a press after which only a button goes grey no longer counts as one that changed nothing. Open: the same page on the phone.
- [x] H15 A long page of the web is read where it lies, and a whole book in two pieces. Proof 2026-12-31, on the iPhone, in Safari, at home, every page made by others: a novel of 82,000 words, all eleven chapters summed up and
      twelve questions about details answered, 12 of 12 right by the key that was written before (`benchmark/others.json`, P04), 48.6 s from his last word to the whole answer and 24 s to its first sentence, three thoughts. The same
      book in pieces of 24,000 letters an hour before: 123.8 s, 23 thoughts, 12 of 12. A regulation of a ministry in Turkish with sums to be worked out from it (P08): 12.6 s, two thoughts, every point right. Before that one
      `read down` took 8 s for five screens. What it costs: 240,000 letters are found in 1.2 s, read in 2.1 s and brought to rest in 0.7 s. Other apps are still gone through screen by screen. Open: over mobile data.
- [x] H16 Forms and long pages of the web in Safari. Four things that only the iPhone showed, 2026-12-31, each mended the same night: a page is no longer walked through to its end after each reading (0.7 to 1.0 instead of 2.3 to 2.8 s) and a name is asked for and not
      scrolled for (#349); a field that the page has chosen itself takes what is written (0.9 instead of 5 s), and "Turkey" is chosen from a list of two hundred countries in 4.1 s, where it was "not in the list" (#353); a clock on the page keeps nobody waiting, and what
      Safari's bar lies over is read. Open: over mobile data, a whole order, and the last two on the phone in a whole request.
- [x] H17 The keypad of a locked phone comes after 3.6 s, six times of six, and not after 6.4 to 12.4 (#345). A planned job found a phone that had been locked for 11 min: open 5.0 s after its time, done after 9.2
      (2026-12-31).
- [~] H18 What the owner's own requests of one morning showed, and a task of the benchmark beside them, mended the same morning (2026-12-31). 88 touches on places without a name, all from one
      thought, took 100 of 125 s: before each of them whoever judges was asked with the same words to the letter. What he has called harmless is asked once now (#366). A press on the button while a written
      request was done was heard after 8 s, because the app held the sound itself (#366). After a part of a job in a browser the phone went back from the very page that said that it was done, and
      a heading of the web was said to be pressed while the button of the same name stood further down (#365). A page that was just read is not read again, and a form of the web that has gone on is not
      waited for (#362). The app hears over its line whether it may make a sound, also without a page (#361): after a night of silent tests it had stayed mute, and a question went unheard. What a page of the web has
      said of its texts is not asked for once more, which was 57 % of the time of 105 readings on the phone (#372). Open: each of them on the phone, in numbers.
- [~] H19 Pages of the web are read as Safari brings them. The first tries on the free phone after #372 showed that nothing of a page was ever taken as told there: iOS gives everything on it two traits that no page of a test had.
      With them known, 1,165 of 1,662 things on six pages need not be asked, and each of these says letter for letter the same when it is. The bars of Safari are there half a second before the page and were taken for it, and a page that
      is open already is loaded anew a moment later: 3 of 8 pages were gone through with a finger because of that, and none of 5 now. "Open it and sum it up in three sentences" takes 3.7 to 3.9 instead of 13.9 and 14.8 s, a question that
      needs six pages of a guide 34.3 instead of 113.5 s, every detail of it right. And the five things that Safari has on every page made one page of two short ones, so that the last button of an order was not pressed; that was
      found by the browser of the tests once it had all five. On the phone, 2026-12-31, at home. Open: over mobile data, and an order in a shop. Mended after that and not on the phone yet: a page with more than ten thousand things on it
      is gone through screen by screen and no longer ends the reader each time (#381); a name that a page does not have is told after about 1 s instead of 4.6 (32 of 737 presses, #384); and a page that leaves its lines to be drawn once
      somebody comes near them is not taken for read to its end (#385). And a link was pressed and 0.26 s later the page before was read in place of the next one, or the bare name of that one, as "all there is": the pages of the tests
      are there at once, and those of the internet are not. Safari's cross says that a page is on its way, and now it is waited for, up to 6 s. On a real iOS in a simulator with a slow server, 14 of 14 pages are read to their end: late
      ones, some that stop in the middle, in a tab of their own, and from a page that never ends loading. The way back is Safari's own button, 0.13 instead of 2 s. Open: on the phone.
- [~] H20 The agent on a real iOS, without the phone. A simulator answers the same questions as an iPhone, so our reader, the agent and the real model work on the real Safari there, with its calendar and its keyboard
      (`mac/tests/real_ios.rs`, `tools/simulator-eyes.m`). Six hard tasks of the benchmark on 2026-12-31: an exam of 40 questions, 40 points in 117 s; an order in a shop whose first choice sells out at the checkout, 14 of 14 demands
      in 91 s; a shopping plan over two days, 14 of 14 in 203 s; three train tickets with seats and a card, 12 of 12 in 63 s; a train that was only asked for, 27 s; and two long readings, 57 of 58. That evening, with answers and boxes ticked where they stand, the exam took 73 s, the order 78 and the plan 182. Found that way and mended the same
      day: a day and a time are chosen with a line each (before, three thoughts more); on a long form the mail address and the day of birth were written over the name, and each line was told to be done; iOS says yes to a press on what
      the page has written anew since, and nothing happens; it opens no list over half of which the bar of Safari lies; marks of lists were told as buttons. On the
      phone the same afternoon, silently, on the Wi-Fi at home: the exam, 40 points in 198 s, after the first mending in 131, then in 120, with answers marked where they stand in 97 and with boxes, too, in 74; the first day of the plan, 300.05 € with its coupon, in 78 s; the train, 17.8 and then 14.7 s; a form
      with a day, a time, a day of next year and one of 1985, 38.5 and then 20.4 s. Only the phone showed that it tells the button that closes a calendar, which a simulator does not (#393), and that a list below the bar of Safari is
      touched through the bar, so that the address opened (#394). The lines of a run done once more without a model showed that a list which was pressed while the one before it was closing did not open, and that the finger that was
      to move it opened the tabs of Safari. Ten more tasks that evening, in the simulator: seven were right at first and all ten after what they showed was mended. A lamp and a pan chosen among all of a shop, with its best
      voucher, up to the last look, 82 s; a travel set, 114 s; a return, a cancelled order and a new basket, 147 s; two trains changed within what each may cost, 105 s, before 198 s and told as not done; an exam of ten pages with tables
      and graphs, 40 points in 246 s; an application of six pages with an account number that no model has seen, 213 s, of which the hands of the simulator type 95; three plans that are changed or taken up again, 153, 77 and 54 s; and an
      order looked up in 12 s. Most of what was left were thoughts, one after each page that was read. Now the lines may go on to the next page after a read, and all of it is told together: seven tasks in the browser of the tests took
      308 instead of 388 s with 101 instead of 177 thoughts, all right with and without it, and a book of 24 chapters 39 instead of 67 s with 4 instead of 27.
      All forty tasks that are not kept back, one run each on the real iOS the same night: 35 right, 47 minutes, 717 thoughts. Of the other five, two reports of 30 and 54 things left out one or two; two answers
      about a chart were right and were marked under another question with the same months; something was put into a basket by mistake and taken out again; and something was told as taken away that was not. Now what
      no way was found for has to be said. Patterns of real sites, tried one by one there, showed three things nobody had seen: a question that a page asks (`confirm`, a download) left the screen empty for our
      reader; of a row or a table that goes on to the right only what is in sight was told, and no word of the rest; and a calendar whose days come a moment after what closes it was taken for a list without
      the day, which cost a form 70 s. All three are mended and tried there again. On the next morning
      the exam, the application and the shopping plan that had failed were right, three of three: 40 points, and the form in 124 instead of 219 s with each of its four days in one line. What had kept the calendar
      back was the keyboard: what lay under it was told once it was gone, and looked like a list of the page. And to open somebody's post no longer asks whether it may be sent ("gönderi" is not "gönder").
      Open: these on the phone; an order with a payment, whose card wants his yes; mobile data.

## 14 Chats, and several agents at once

His word of 2027-01-02 (`docs/superpowers/specs/2027-01-02-chats-design.md`). When this was written none of it had been on the phone.

- [~] C1 A question is answered in his own words, and words go into a request that is under way without ending it (#408). Words agree to nothing: a step that asks goes ahead only with its key, or his face for the vault. Consent with the real judge, 2027-01-02: 67 of 67, no step taken
      for words. Open: on the phone.
- [~] C2 Every request has a chat of its own, with its steps, the pictures of what the agent has looked at, and the answer as it is written; something new ends nothing (#409). Simulator, iOS 27.2, 2027-01-02: 200 chats there again after the app was ended, and an answer of 1,700 letters while it
      runs in with 3 late frames of 573. With long answers among short ones it opened on an empty page until #411 (`ios/Tests/ChatEndTests.swift`). Open: on the phone, where a debug build tells the log of
      the Mac how the frames of each real answer came ("frames of an answer").
- [~] C3 Up to three requests at once, inside the app (#410) and with the Mac at home. One has the screen, the others think, search or have the app do something. Tests break every moment of two jobs beside each other, and nothing is done twice. A single request takes as long as before, 17.0 and
      17.1 ms on the simulated phone without a model. Proof: three requests done beside each other on the phone (`freefall rehearse "new:…"` for each). Open: that, and the same over mobile data with a Mac,
      which does one after the other there.
- [~] C4 Where two or three things have to be looked up each by itself, the agent gives each to a helper; they leave each other notes, and only the agent of the chat does anything (#410). Sixteen requests to the real model, 2027-01-02: six to be compared got helpers and ten plain questions got none.
      Proof: three places compared by three helpers on the phone, and one appointment written by the agent of the chat. Open: that.
