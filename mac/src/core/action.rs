//! The lines the model answers with.

#[derive(Debug, Clone, PartialEq)]
pub enum Aim {
    /// An item of the screen the model was shown.
    Number(usize),
    /// Something the model expects to be there when the phone gets to this line.
    Name(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Open { app: String, link: Option<String> },
    /// Goes to what an app finds for some words.
    Find { app: String, words: String },
    Tap(Aim),
    Hold(Aim),
    Type(Aim, String),
    Set(Aim, String),
    Enter,
    Scroll(Direction),
    Back,
    Home,
    Wait,
    /// Go on only if this can be read on the screen.
    Expect(String),
    /// The model wants to see the screen before it goes on.
    Look,
    /// The model wants a picture, because the list does not tell enough.
    Picture,
    /// Touches a place on the picture, in thousandths of its width and height.
    Touch(u32, u32),
    /// Does a task later or again and again.
    Schedule { when: String, task: String },
    Unschedule(u32),
    /// Something the phone does without its screen: its name and what stood in quotes.
    Order(String, Vec<String>),
    Answer(String),
    /// The answer is whatever the screen shows for this name.
    AnswerValue(String),
    Done(String),
    Fail(String),
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Unreadable {
    #[error("not an action line: {0}")]
    Action(String),
    /// It does not even begin like one.
    #[error("not an action line: {0}")]
    Talk(String),
}

pub fn parse(line: &str) -> Result<Action, Unreadable> {
    let line = line.trim();
    let (verb, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim();
    let unreadable = || Unreadable::Action(line.to_owned());
    let words = || quoted(rest).map(|(text, _)| text).unwrap_or_else(|| rest.to_owned());
    Ok(match verb.to_lowercase().as_str() {
        "open" | "launch" => {
            let (app, after) = quoted(rest).ok_or_else(unreadable)?;
            let link = after.trim().strip_prefix("at").and_then(|link| quoted(link)).map(|(link, _)| link);
            Action::Open { app, link }
        }
        "find" => {
            let (app, after) = quoted(rest).ok_or_else(unreadable)?;
            Action::Find { app, words: quoted(after).ok_or_else(unreadable)?.0 }
        }
        "tap" => Action::Tap(aim(rest).ok_or_else(unreadable)?.0),
        "hold" => Action::Hold(aim(rest).ok_or_else(unreadable)?.0),
        "type" => {
            let (aim, after) = aim(rest).ok_or_else(unreadable)?;
            Action::Type(aim, quoted(after).ok_or_else(unreadable)?.0)
        }
        "set" => {
            let (aim, after) = aim(rest).ok_or_else(unreadable)?;
            Action::Set(aim, quoted(after).ok_or_else(unreadable)?.0)
        }
        "enter" => Action::Enter,
        "scroll" => Action::Scroll(match rest.to_lowercase().as_str() {
            "down" => Direction::Down,
            "up" => Direction::Up,
            _ => return Err(unreadable()),
        }),
        "back" => Action::Back,
        "home" => Action::Home,
        "wait" => Action::Wait,
        "look" => Action::Look,
        "picture" => Action::Picture,
        "touch" => {
            let mut numbers = rest.split([',', ' ']).filter(|part| !part.is_empty()).map(str::parse);
            match (numbers.next(), numbers.next()) {
                (Some(Ok(x)), Some(Ok(y))) if x <= 1000 && y <= 1000 => Action::Touch(x, y),
                _ => return Err(unreadable()),
            }
        }
        "schedule" => {
            let (when, after) = quoted(rest).ok_or_else(unreadable)?;
            Action::Schedule { when, task: quoted(after).ok_or_else(unreadable)?.0 }
        }
        "unschedule" => Action::Unschedule(rest.parse().map_err(|_| unreadable())?),
        "alarm" | "timer" | "remind" | "event" | "agenda" | "weather" => {
            let mut words = Vec::new();
            let mut left = rest;
            while let Some((word, after)) = quoted(left) {
                words.push(word);
                left = after;
            }
            // numbers are often written without quotes
            if words.is_empty() && !rest.is_empty() {
                words.push(rest.to_owned());
            }
            Action::Order(verb.to_lowercase(), words)
        }
        "expect" => Action::Expect(quoted(rest).ok_or_else(unreadable)?.0),
        "answer" => match rest.strip_prefix("value of").or_else(|| rest.strip_prefix('=')) {
            Some(name) => Action::AnswerValue(quoted(name).ok_or_else(unreadable)?.0),
            None => Action::Answer(words()),
        },
        "done" => Action::Done(words()),
        "fail" => Action::Fail(words()),
        _ => return Err(Unreadable::Talk(line.to_owned())),
    })
}

fn aim(text: &str) -> Option<(Aim, &str)> {
    let text = text.trim_start();
    if text.starts_with('"') {
        return quoted(text).map(|(name, after)| (Aim::Name(name), after));
    }
    let digits = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    Some((Aim::Number(text[..digits].parse().ok()?), &text[digits..]))
}

/// The first quoted text and what follows it. A quote inside it is written \".
fn quoted(text: &str) -> Option<(String, &str)> {
    let start = text.find('"')? + 1;
    let mut found = String::new();
    let mut characters = text[start..].char_indices().peekable();
    while let Some((at, character)) = characters.next() {
        match character {
            '\\' => match characters.next()? {
                (_, 'n') => found.push('\n'),
                (_, escaped) => found.push(escaped),
            },
            '"' => return Some((found, &text[start + at + 1..])),
            other => found.push(other),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_read() {
        let name = |text: &str| Aim::Name(text.into());
        for (line, expected) in [
            ("tap 12", Action::Tap(Aim::Number(12))),
            ("tap \"Hakkında\"", Action::Tap(name("Hakkında"))),
            ("type 3 \"Ahmet \\\"Can\\\"\"", Action::Type(Aim::Number(3), "Ahmet \"Can\"".into())),
            ("type \"Ara\" \"pil\"", Action::Type(name("Ara"), "pil".into())),
            ("open \"Ayarlar\" at \"prefs:root=General\"", Action::Open { app: "Ayarlar".into(), link: Some("prefs:root=General".into()) }),
            ("open \"Saat\"", Action::Open { app: "Saat".into(), link: None }),
            ("find \"App Store\" \"Duolingo\"", Action::Find { app: "App Store".into(), words: "Duolingo".into() }),
            ("answer value of \"iOS Sürümü\"", Action::AnswerValue("iOS Sürümü".into())),
            ("answer \"27.2\"", Action::Answer("27.2".into())),
            ("touch 500, 120", Action::Touch(500, 120)),
            ("schedule \"daily 08:00\" \"Hava nasıl?\"", Action::Schedule { when: "daily 08:00".into(), task: "Hava nasıl?".into() }),
            ("unschedule 2", Action::Unschedule(2)),
            ("timer 600", Action::Order("timer".into(), vec!["600".into()])),
            ("event \"Dişçi\" \"2026-12-25 15:00\"", Action::Order("event".into(), vec!["Dişçi".into(), "2026-12-25 15:00".into()])),
            ("scroll down", Action::Scroll(Direction::Down)),
            ("done tamam", Action::Done("tamam".into())),
        ] {
            assert_eq!(parse(line), Ok(expected), "{line}");
        }
    }

    #[test]
    fn anything_else_is_refused() {
        for line in ["tap", "tap now", "scroll left", "I will tap 3", "type 3 no quotes", "touch 2000 1", "open Saat"] {
            assert!(parse(line).is_err(), "{line}");
        }
        // who forgot the quotes meant to do something, who explains himself did not
        assert!(matches!(parse("open Saat"), Err(Unreadable::Action(_))) && matches!(parse("The owner asked for Apple Music."), Err(Unreadable::Talk(_))));
    }
}
