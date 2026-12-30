# What others know about an app

Freefall learns the pages of an app by using it. What nobody can see there in one look you can write down here, without knowing Rust: one text file for each app, named by its bundle id, such as `com.apple.mobilenotes.txt`.

```text
Notes
Bundled with iOS 27; Apple's iPhone User Guide, read on 2026-12-30, not tried on a phone.
The search also finds text inside scans.
```

- **The first line** is the name of the app under its icon, in English.
- **The second line** says with which version of the app and of iOS it was seen, how, and on which day, written as `2026-12-30`.
- **Then one to twelve facts,** one a line, in plain English, at most 160 letters. Names of keys and pages stand in "quotation marks", as the app shows them.

**Good** is a fact that changes what somebody does there: `A list loads only after a pull.` **Bad** is an opinion, or what one look shows: `This app is the best and has a search.`

**Not in here:** anything about a person, passwords, how to get round a question or a payment, advertising, eight or more digits in a row, and links that do not begin with https.

These lines are told to whoever thinks when somebody names the app, as content of others. They allow nothing. What is asked, refused or hidden is decided by code that never reads them.

Add your file to `APP_FACTS` in [`mac/src/core/atlas.rs`](../src/core/atlas.rs), run `cd mac && cargo test atlas`, and say in your pull request where each fact comes from or how you tried it.
