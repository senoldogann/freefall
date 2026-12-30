//! What was done once on an English phone and is known again: the same words with other names in them, and what only looks like it.

use freefall::agent::{Outcome, Report};
use freefall::core::habit::{self, Habit};
use freefall::core::lesson::Nothing;
use freefall::language::Language;
use freefall::teacher;
use jiff::civil::DateTime;

fn habit(pattern: &str, lines: &[&str]) -> Habit {
    Habit::new(pattern, lines.iter().map(|line| (*line).to_owned()).collect(), DateTime::default())
}

/// The first line that the pattern leads to for each of these, `None` where somebody has to think.
fn asked(learned: &Habit, sentences: &[(&str, Option<&str>)]) {
    let first = |said: &str| habit::recall(std::slice::from_ref(learned), said, &[]).map(|(_, lines)| lines[0].clone());
    let wrong: Vec<_> = sentences.iter().map(|(said, expected)| (said, first(said), expected)).filter(|(_, known, expected)| known.as_deref() != **expected).collect();
    assert!(wrong.is_empty(), "{}: {wrong:#?}", learned.pattern);
}

#[test]
fn a_page_in_the_store_is_known_with_another_name() {
    Language::English.within(|| {
        // from "open the Duolingo page in the App Store"
        let page = habit("open the * page in the App Store", &["find \"App Store\" \"*1\"", "tap \"*1\"", "done \"The *1 page is open.\""]);
        asked(&page, &[
            ("open the Spotify page in the App Store", Some("find \"App Store\" \"Spotify\"")),
            ("Open the Google Maps page in the App Store.", Some("find \"App Store\" \"Google Maps\"")),
            ("can you open the Netflix page in the app store please", Some("find \"App Store\" \"Netflix\"")),
            ("open the Spotify page in the App Store and install it", None),
            ("don't open the Spotify page in the App Store", None),
            ("open the second page in the App Store", None),
            ("open the page of my bank page in the App Store", None),
            ("open the Spotify for Kids page in the App Store", None),
            ("open the page in the App Store", None),
            ("open the Spotify page on my Mac", None),
        ]);
    });
}

#[test]
fn a_search_is_known_with_other_words() {
    Language::English.within(|| {
        // from "search for jazz on YouTube"
        let search = habit("search for * on YouTube", &["find \"YouTube\" \"*1\"", "done \"Here is *1.\""]);
        asked(&search, &[
            ("search for Miles Davis on YouTube", Some("find \"YouTube\" \"Miles Davis\"")),
            ("could you search for lo-fi beats on YouTube", Some("find \"YouTube\" \"lo-fi beats\"")),
            ("search for Call of Duty trailers on YouTube", Some("find \"YouTube\" \"Call of Duty trailers\"")),
            ("search for how to close all apps on YouTube", None),
            ("search for it on YouTube", None),
            ("search for that song I heard on YouTube", None),
            ("search for Miles Davis on YouTube and play it", None),
            ("search for Miles Davis on Spotify", None),
            ("how do I search for Miles Davis on YouTube", None),
            ("search for Miles Davis", None),
            ("search for jazz, actually rock on YouTube", None),
        ]);
    });
}

#[test]
fn a_message_is_written_only_as_he_says_it() {
    Language::English.within(|| {
        // from "send Tom a message saying I am on my way"
        let send = habit("send * a message saying *", &["find \"WhatsApp\" \"*1\"", "tap \"*1\"", "type \"Message\" \"*2\"", "tap \"Send\""]);
        asked(&send, &[
            ("send Anna a message saying see you at five", Some("find \"WhatsApp\" \"Anna\"")),
            ("send Anna Smith a message saying I'm running late", Some("find \"WhatsApp\" \"Anna Smith\"")),
            ("send Anna a message saying something nice", None),
            ("send Anna a message saying hi on Telegram", None),
            ("send Anna a message saying hi by email", None),
            ("send Anna a message saying that I love her", None),
            ("send Anna a message about dinner", None),
            ("send them a message saying hello", None),
            ("send everyone a message saying hello", None),
            ("send Anna a message saying hello and call Tom", None),
            ("send Anna and Tom a message saying hello", None),
            ("send Anna a message", None),
            ("don't send Anna a message saying hello", None),
        ]);
        let written = habit::recall(std::slice::from_ref(&send), "send Anna a message saying I'm running late, please", &[]).map(|(_, lines)| lines[2].clone());
        assert_eq!(written.as_deref(), Some("type \"Message\" \"I'm running late\""));
        // where nothing says that these are the words, nothing is written
        let loose = habit("text * *", &["find \"Messages\" \"*1\"", "type \"Message\" \"*2\"", "tap \"Send\""]);
        asked(&loose, &[("text Anna I am late", None), ("text Anna a birthday poem", None)]);
    });
}

#[test]
fn somebody_is_looked_up_under_the_name_the_phone_has() {
    Language::English.within(|| {
        let names = [freefall::core::fact::Name { said: "mom".into(), means: "Jane Doe".into() }];
        let show = habit("call * on FaceTime", &["find \"FaceTime\" \"*1\""]);
        let song = habit("play * on Spotify", &["find \"Spotify\" \"*1\""]);
        let first = |learned: &Habit, said: &str| habit::recall(std::slice::from_ref(learned), said, &names).map(|(_, lines)| lines[0].clone());
        assert_eq!(first(&show, "call mom on FaceTime").as_deref(), Some("find \"FaceTime\" \"Jane Doe\""));
        assert_eq!(first(&song, "play Mom on Spotify").as_deref(), Some("find \"Spotify\" \"Mom\""));
    });
}

#[test]
fn a_question_that_leaves_the_place_out_is_not_answered_from_before() {
    Language::English.within(|| {
        let weather = [habit("what's the weather tomorrow", &["open \"Weather\"", "look"]), habit("what time is it", &["open \"Clock\"", "look"])];
        let after = |said: &str| habit::recall_after(&weather, said, &[], Some(("what's the weather in London", "It is cloudy in London.")));
        assert_eq!(after("what's the weather tomorrow"), None);
        assert_eq!(after("what time is it"), None);
        // nothing was named before, so nothing can be meant
        let alone = habit::recall_after(&weather, "what time is it", &[], Some(("set a timer", "the timer is set")));
        assert!(alone.is_some());
    });
}

#[test]
fn what_was_learned_in_one_language_is_not_asked_in_the_other() {
    let turkish = habit("Spotify'da * çal", &["find \"Spotify\" \"*1\""]);
    // a pattern that the other language could read by chance
    let same_words = habit("Spotify aç *", &["open \"Spotify\""]);
    let english = Language::English.within(|| habit("play * on Spotify", &["find \"Spotify\" \"*1\""]));
    let both = [turkish.clone(), same_words, english];
    let known = |said: &str| habit::recall(&both, said, &[]).map(|(pattern, _)| pattern);
    assert_eq!(known("Spotify'da Sezen Aksu çal").as_deref(), Some("Spotify'da * çal"));
    assert_eq!(known("play Adele on Spotify"), None);
    Language::English.within(|| {
        assert_eq!(known("play Adele on Spotify").as_deref(), Some("play * on Spotify"));
        assert_eq!(known("Spotify'da Sezen Aksu çal"), None);
        assert_eq!(known("Spotify aç Adele"), None);
    });
}

#[test]
fn the_files_are_as_the_version_before_wrote_them() {
    let turkish = serde_json::to_string(&habit("Spotify'da * çal", &["look"])).expect("written");
    assert!(!turkish.contains("language"), "{turkish}");
    let english = serde_json::to_string(&Language::English.within(|| habit("play * on Spotify", &["look"]))).expect("written");
    assert!(english.contains(r#""language":"en""#), "{english}");
    assert_eq!(serde_json::from_str::<Habit>(&english).map(|habit| habit.language).ok(), Some(Language::English));
    assert_eq!(serde_json::from_str::<Habit>(&turkish).map(|habit| habit.language).ok(), Some(Language::Turkish));
}

#[test]
fn nothing_is_learned_from_a_request_that_did_not_work() {
    let way = vec!["find \"App Store\" \"Duolingo\"".to_owned(), "tap \"Duolingo\"".to_owned()];
    let report = |outcome: Outcome| Report { outcome, way: way.clone(), page: String::new(), thoughts: 3, is_out_of_date: false, gap: None, steps: Vec::new(), apps: None, sources: Vec::new() };
    Language::English.within(|| {
        for outcome in [Outcome::Failed("No such app.".into()), Outcome::Stopped] {
            let ready = teacher::ready("open the Duolingo page in the App Store", &report(outcome), false, false);
            assert_eq!(ready.map(|_| ()), Err(Nothing::Unfinished));
        }
        assert!(teacher::ready("open the Duolingo page in the App Store", &report(Outcome::Done("Open.".into())), false, false).is_ok());
    });
}

#[test]
fn nothing_that_shows_just_anything_is_learned_for_one_app() {
    let lines = ["open \"Settings\"".to_owned(), "tap \"*1\"".to_owned()];
    Language::English.within(|| {
        assert!(habit::is_too_wide("open the * page", &lines) && habit::is_too_wide("show me *", &lines));
        assert!(!habit::is_too_wide("open the * page in Settings", &lines) && !habit::is_too_wide("open the battery page", &lines));
    });
}
