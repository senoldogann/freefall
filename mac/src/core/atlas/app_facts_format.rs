//! What every file in `mac/apps` has to obey (`mac/apps/README.md`). Only a test: nothing of this runs while a request is done.

use std::collections::BTreeSet;

use super::APP_FACTS;

/// What is wrong with a file, if anything. `name`: the app as it stands under its icon.
fn fault(name: &str, text: &str) -> Option<&'static str> {
    let lines: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    let (Some(first), Some(second)) = (lines.first(), lines.get(1)) else { return Some("the name and where it was seen are missing") };
    let is_link = |word: &str| word.contains("://") && !word.starts_with("https://");
    let has_date = second.split([' ', ',', ';', '.']).any(|word| word.len() == 10 && word.parse::<jiff::civil::Date>().is_ok());
    match () {
        () if *first != name => Some("the first line is not the name of the app"),
        () if !second.contains("iOS ") || !has_date => Some("the second line does not say with which iOS, and when"),
        () if !(3..=14).contains(&lines.len()) => Some("there is no fact, or more than twelve"),
        () if lines.iter().any(|line| line.trim().is_empty() || line.chars().count() > 160) => Some("a line is empty or has more than 160 letters"),
        () if text.chars().any(|letter| letter != '\n' && letter.is_control()) => Some("a control character"),
        () if text.split(|letter: char| !letter.is_numeric()).any(|run| run.chars().count() >= 8) => Some("eight digits in a row"),
        () if text.split_whitespace().any(is_link) => Some("a link that is not https"),
        () => None,
    }
}

#[test]
fn every_file_obeys_the_form_and_is_compiled_in() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("apps");
    let there: BTreeSet<String> = std::fs::read_dir(folder).expect("the folder").map(|file| file.expect("a file").file_name().into_string().expect("a name")).collect();
    let known: BTreeSet<String> = APP_FACTS.iter().map(|(id, ..)| format!("{id}.txt")).chain(["README.md".to_owned()]).collect();
    assert_eq!(there, known, "a file is missing in APP_FACTS or in mac/apps");
    for (id, name, text) in APP_FACTS {
        assert_eq!(fault(name, text), None, "{id}.txt");
    }
}

#[test]
fn a_file_that_does_not_obey_is_refused() {
    const GOOD: &str = "Sample\nSample 1.2 on iOS 27; tried on 2026-12-30.\nA list loads only after a pull.\n";
    assert_eq!(fault("Sample", GOOD), None);
    let long = "ç".repeat(161);
    for (from, to) in [("Sample\n", "Other\n"), ("iOS 27", "a phone"), ("2026-12-30", "2026-02-31"), ("A list loads only after a pull.", ""), ("after", "\u{7}"), ("pull", "12345678"), ("pull", "http://example.com"), ("A list", long.as_str())] {
        assert!(fault("Sample", &GOOD.replacen(from, to, 1)).is_some(), "{from:?} -> {to:?}");
    }
    assert!(fault("Sample", &(GOOD.to_owned() + &"One more.\n".repeat(12))).is_some());
}
