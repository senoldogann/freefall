//! The service on the Mac speaks as the app told it last, also in what it begins on the way. A program of its own, because that holds for all that runs in it.

use freefall::companion::FromApp;
use freefall::core::account::{Allowance, SignIn, notices};
use freefall::language::{Language, both};

fn told(line: &str) -> Language {
    match serde_json::from_str(line) {
        Ok(FromApp::Settings { settings }) => settings.language,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn the_mac_speaks_as_the_app_told_it_last() {
    assert_eq!(told(r#"{"type":"settings","settings":{"mode":"smart","until":null}}"#), Language::Turkish, "an app from before");
    let yes = both("Evet", "Yes");
    let signed_out = || notices(&SignIn::default(), &Allowance::default(), &jiff::Zoned::now());
    let turkish = signed_out();
    assert_eq!((yes.now(), turkish.len()), ("Evet", 1));

    told(r#"{"type":"settings","settings":{"mode":"smart","until":null,"language":"en"}}"#).becomes_usual();
    assert_eq!((yes.now(), tokio::spawn(async move { yes.now() }).await.expect("told")), ("Yes", "Yes"));
    assert!(signed_out()[0].starts_with("Your Mac") && signed_out() != turkish);
    // the agent on the phone tells its own with every request
    assert_eq!(Language::Turkish.within(|| yes.now()), "Evet");

    Language::Turkish.becomes_usual();
    assert_eq!(yes.now(), "Evet");
}
