//! The lines the model answers with.

use super::job::Need;
use crate::abilities::{self, Deed};

#[derive(Debug, Clone, PartialEq)]
pub enum Aim {
    /// An item of the screen the model was shown.
    Number(usize),
    /// Something the model expects to be there when the phone gets to this line.
    Name(String),
}

impl Action {
    /// The names in braces in what is looked for, pressed or written: people as the owner called them. A link keeps its own, because only the phone
    /// has the numbers, and in the parts of a job they are values.
    pub fn people(&self) -> Vec<String> {
        let mut found = Vec::new();
        self.clone().with_texts(|text| {
            with_people(&text, |name| {
                found.push(name.to_owned());
                String::new()
            })
        });
        found
    }

    /// The same with everybody called as `named` says.
    pub fn with_people(self, named: impl Fn(&str) -> String) -> Self {
        self.with_texts(|text| with_people(&text, &named))
    }

    fn with_texts(self, mut change: impl FnMut(String) -> String) -> Self {
        let mut aim = |aim: Aim| if let Aim::Name(name) = aim { Aim::Name(change(name)) } else { aim };
        match self {
            Self::Tap(one) => Self::Tap(aim(one)),
            Self::Hold(one) => Self::Hold(aim(one)),
            Self::Set(one, value) => Self::Set(aim(one), value),
            Self::Type(one, text) => Self::Type(aim(one), change(text)),
            Self::Find { app, words } => Self::Find { app, words: change(words) },
            Self::Expect(text) => Self::Expect(change(text)),
            // when it is time nobody may be there to say which of two he meant
            Self::Schedule { when, task } => Self::Schedule { when, task: change(task) },
            other => other,
        }
    }
}

/// The text with something else in the place of every name in braces, and of the braces.
pub(crate) fn with_people(text: &str, mut named: impl FnMut(&str) -> String) -> String {
    let mut pieces = text.split('{');
    let first = pieces.next().unwrap_or_default().to_owned();
    pieces.fold(first, |done, piece| match piece.split_once('}') {
        Some((name, rest)) if !name.trim().is_empty() => done + &named(name.trim()) + rest,
        _ => done + "{" + piece,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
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
    /// Has the app fill a field with a part of an entry of its vault, both by their names.
    Fill(Aim, String, String),
    Set(Aim, String),
    Enter,
    Scroll(Direction),
    /// To the beginning of a page, however long it is.
    Top,
    /// Goes on for so many pages and tells all that stands on them.
    ReadOn(Direction, usize),
    /// The same downwards with a picture of each screen, for what stands in no list.
    PictureOn(usize),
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
    PausePlan { id: u32, is_paused: bool },
    /// Something our app does without the screen: its name and what stood in quotes.
    Order(String, Vec<String>),
    /// A question that is looked up on the internet, without the phone.
    Web(String),
    /// A name and an independent question for the internet.
    Help(String, String),
    /// Something the phone does at once when it is told.
    Deed(Deed),
    /// One part of a job, as it was written. `job::read` makes sense of all of them together.
    Part(String),
    /// Hands on to later parts of a job what stands on the screen: under which name, and which texts.
    Keep(String, Vec<String>),
    /// The same with whatever the screen shows for a name, the second one.
    KeepValue(String, String),
    /// Only the owner can go on: what kind of thing it is and what he has to do.
    Need(Need, String),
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

/// What kind of line this is, for the log: nothing that was said, read or written is in it.
pub fn kind(line: &str) -> &str {
    match parse(line) {
        Err(Unreadable::Talk(_)) => "talk",
        _ => line.split_whitespace().next().unwrap_or_default(),
    }
}

/// Whether a text begins in this line that does not end in it, as when a note of several lines is written. Of other lines the
/// end was only forgotten.
pub fn is_unfinished(line: &str) -> bool {
    let has_text = ["type ", "remind ", "event ", "answer ", "done ", "schedule "].iter().any(|verb| line.trim_start().starts_with(verb));
    let mut is_escaped = false;
    let quotes = line.chars().filter(|&letter| {
        let is_quote = letter == '"' && !is_escaped;
        is_escaped = letter == '\\' && !is_escaped;
        is_quote
    });
    if !has_text || quotes.count() % 2 == 0 {
        return false;
    }
    // a quote right after a word ends the text, although one inside it was not written as \"; after a space it begins another one
    let Some(before) = line.trim_end().strip_suffix('"') else { return true };
    let is_escaped = before.chars().rev().take_while(|letter| *letter == '\\').count() % 2 == 1;
    is_escaped || before.ends_with(char::is_whitespace)
}

/// Some models write the step right behind a sentence about it, without a new line: `Listeyi açıyorum.tap 3`. The step of such a line, if
/// it begins right after the end of the sentence, without a space, and is a whole line by itself. Whoever only speaks of a step writes no such
/// line. Of 105 lines that meta/muse-glimmer-1.5 wrote beside its steps in 14 requests, 97 were such (2026-12-29).
pub fn unglued(line: &str) -> Option<&str> {
    if !matches!(parse(line), Err(Unreadable::Talk(_))) {
        return None;
    }
    line.char_indices()
        .filter(|(_, letter)| matches!(letter, '.' | ';' | ':' | '!' | '?' | '…'))
        .map(|(at, letter)| &line[at + letter.len_utf8()..])
        .find(|step| step.starts_with(|letter: char| letter.is_ascii_lowercase()) && parse(step).is_ok())
}

/// What is readable so far. A trailing escape has no letter yet.
pub fn writing(written: &str) -> Option<String> {
    let line = written.trim_start();
    let line = if line.starts_with("answer \"") { line } else { unglued(line)? };
    let text = line.strip_prefix("answer \"")?;
    let escapes = text.bytes().rev().take_while(|byte| *byte == b'\\').count();
    let text = &text[..text.len() - escapes % 2];
    let (plain, _) = quoted(&format!("\"{text}\""))?;
    (!plain.is_empty()).then_some(plain)
}

/// The opening of a long answer that is still being written: what stands before its first empty line, which is all of it that is said
/// aloud (`prompt`: "first one or two plain sentences … then \n\n"). It can be said while the rest is written. `written` is what the model
/// has written of the lines nobody has taken yet; only the one it is writing counts.
pub fn opening(written: &str) -> Option<String> {
    let line = written.rsplit('\n').next()?;
    let line = unglued(line).unwrap_or(line).trim_start();
    let (opening, _) = line.strip_prefix("answer \"")?.split_once("\\n\\n")?;
    let opening = opening.replace("\\\"", "\"").replace("\\n", " ").trim().to_owned();
    // a line that is over is taken at once
    (is_unfinished(line) && !opening.is_empty()).then_some(opening)
}

pub fn parse(line: &str) -> Result<Action, Unreadable> {
    let line = line.trim();
    let (verb, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let rest = rest.trim();
    let unreadable = || Unreadable::Action(line.to_owned());
    let words = || last_quoted(rest).unwrap_or_else(|| rest.to_owned());
    Ok(match verb.to_lowercase().as_str() {
        "open" => {
            let (app, after) = quoted(rest).ok_or_else(unreadable)?;
            let link = after.trim().strip_prefix("at").and_then(last_quoted);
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
            Action::Type(aim, last_quoted(after).ok_or_else(unreadable)?)
        }
        "fill" => {
            let (aim, after) = aim(rest).ok_or_else(unreadable)?;
            let [entry, part] = <[String; 2]>::try_from(all_quoted(after)).map_err(|_| unreadable())?;
            Action::Fill(aim, entry, part)
        }
        "set" => {
            let (aim, after) = aim(rest).ok_or_else(unreadable)?;
            // numbers are often written without quotes
            let bare = || Some(after.trim()).filter(|value| value.parse::<f64>().is_ok()).map(str::to_owned);
            Action::Set(aim, quoted(after).map(|(value, _)| value).or_else(bare).ok_or_else(unreadable)?)
        }
        "enter" => Action::Enter,
        "help" => {
            let (name, rest) = argument(rest).ok_or_else(unreadable)?;
            let (task, rest) = argument(rest).ok_or_else(unreadable)?;
            let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
            if !rest.trim().is_empty() || !(1..=3).contains(&name.split_whitespace().count()) || !name.chars().all(|c| c.is_alphanumeric() || " -'".contains(c)) || task.trim().is_empty() {
                return Err(unreadable());
            }
            Action::Help(name, task)
        }
        // one in twenty is written without the quotes, and to ask again costs a thought (2027-01-02)
        "web" if rest == super::prompt::AS_HE_SAID => Action::Web(rest.to_owned()),
        "web" => Action::Web(last_quoted(rest).ok_or_else(unreadable)?),
        "scroll" if rest == "top" => Action::Top,
        "scroll" => Action::Scroll(direction(rest).ok_or_else(unreadable)?),
        "read" => {
            let (way, pages) = rest.split_once(char::is_whitespace).unwrap_or((rest, "5"));
            Action::ReadOn(direction(way).ok_or_else(unreadable)?, pages.trim().parse::<usize>().map_err(|_| unreadable())?.clamp(1, MOST_OF_A_BOOK))
        }
        "back" => Action::Back,
        "home" => Action::Home,
        "wait" => Action::Wait,
        "look" => Action::Look,
        "picture" if rest.is_empty() => Action::Picture,
        "picture" => {
            let (way, pages) = rest.split_once(char::is_whitespace).unwrap_or((rest, "5"));
            let is_down = direction(way) == Some(Direction::Down);
            Action::PictureOn(pages.trim().parse::<usize>().ok().filter(|_| is_down).ok_or_else(unreadable)?.clamp(1, MOST_PICTURES))
        }
        "touch" => {
            let mut numbers = rest.split([',', ' ']).filter(|part| !part.is_empty()).map(str::parse);
            match (numbers.next(), numbers.next()) {
                (Some(Ok(x)), Some(Ok(y))) if x <= 1000 && y <= 1000 => Action::Touch(x, y),
                _ => return Err(unreadable()),
            }
        }
        "schedule" => {
            let (when, after) = quoted(rest).ok_or_else(unreadable)?;
            Action::Schedule { when, task: last_quoted(after).ok_or_else(unreadable)? }
        }
        verb @ ("pause_plan" | "resume_plan") => Action::PausePlan { id: rest.parse().map_err(|_| unreadable())?, is_paused: verb == "pause_plan" },
        "unschedule" => Action::Unschedule(rest.parse().map_err(|_| unreadable())?),
        "part" => Action::Part(line.to_owned()),
        "keep" => {
            let (name, after) = rest.split_once(char::is_whitespace).ok_or_else(unreadable)?;
            match (after.trim().strip_prefix("value of"), all_quoted(after)) {
                (Some(of), _) => Action::KeepValue(name.to_owned(), quoted(of).ok_or_else(unreadable)?.0),
                (None, texts) if !texts.is_empty() => Action::Keep(name.to_owned(), texts),
                _ => return Err(unreadable()),
            }
        }
        "need" => {
            let (kind, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            match quoted(after) {
                Some((what, _)) => Action::Need(Need::read(kind), what),
                None if after.trim().is_empty() => Action::Need(Need::read(kind), String::new()),
                // "need the two icons; scroll down." was a thought, and the request stopped for him (2027-01-01)
                None => return Err(Unreadable::Talk(line.to_owned())),
            }
        }
        "alarm" | "timer" | "remind" | "event" | "agenda" | "weather" | "near" | "alarms" | "silence" | "phone" | "here" => {
            let mut words = all_quoted(rest);
            // numbers are often written without quotes
            if words.is_empty() && !rest.is_empty() {
                words.push(rest.to_owned());
            }
            Action::Order(verb.to_lowercase(), words)
        }
        "expect" => Action::Expect(quoted(rest).ok_or_else(unreadable)?.0),
                    "answer" => match rest.strip_prefix("value of") {
            Some(name) => Action::AnswerValue(quoted(name).ok_or_else(unreadable)?.0),
            // whoever counts once more writes the whole answer again, right behind the first, and means the second
            None => Action::Answer(rest.rfind("\"answer \"").and_then(|at| last_quoted(&rest[at + 1..])).unwrap_or_else(words)),
        },
        "done" => Action::Done(words()),
        "fail" => Action::Fail(words()),
        verb => match abilities::read(verb, rest) {
            Some(deed) => Action::Deed(deed.ok_or_else(unreadable)?),
            None => return Err(Unreadable::Talk(line.to_owned())),
        },
    })
}

/// Nobody waits longer than it takes to go through so many screens at once.
pub const MOST_PAGES: usize = 10;

/// Of a document without text whoever thinks has nothing to say before he has seen its end: seventeen sheets took three thoughts of ten screens each (2026-12-31).
const MOST_PICTURES: usize = 20;

/// Of a page of the web, which is read where it lies, as much at once as stands on so many screens.
const MOST_OF_A_BOOK: usize = 100;

fn direction(word: &str) -> Option<Direction> {
    match word.to_lowercase().as_str() {
        "down" => Some(Direction::Down),
        "up" => Some(Direction::Up),
        _ => None,
    }
}

fn aim(text: &str) -> Option<(Aim, &str)> {
    let text = text.trim_start();
    if text.starts_with('"') {
        return quoted(text).map(|(name, after)| (Aim::Name(name), after));
    }
    let digits = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    Some((Aim::Number(text[..digits].parse().ok()?), &text[digits..]))
}

pub fn all_quoted(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut left = text;
    while let Some((text, after)) = quoted(left) {
        found.push(text);
        left = after;
    }
    found
}

/// The quoted text that a line ends with. Quotes inside it are sometimes not written as \", and it must not be cut off there: half of
/// a message would be sent.
pub fn last_quoted(text: &str) -> Option<String> {
    let (words, after) = quoted(text)?;
    let after = after.trim_end();
    let Some(rest) = after.strip_suffix('"').filter(|rest| !rest.is_empty()) else { return Some(words) };
    let (more, _) = quoted(&format!("\"{}\"", rest.replace("\\\"", "\"").replace('"', "\\\"")))?;
    Some(format!("{words}\"{more}"))
}

/// A helper line accepts no intervening words.
pub(crate) fn argument(text: &str) -> Option<(String, &str)> {
    let text = text.trim_start();
    if !text.starts_with('"') { return None }
    quoted(text)
}

/// The first quoted text and what follows it. A quote inside it is written \".
pub fn quoted(text: &str) -> Option<(String, &str)> {
    let start = text.find('"')? + 1;
    let mut found = String::new();
    let mut characters = text[start..].char_indices();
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
    fn only_a_plain_answer_is_shown_as_it_is_written() {
        assert_eq!(writing(r#"answer "Bir \"iki\"\nüç\"#).as_deref(), Some("Bir \"iki\"\nüç"));
        assert_eq!(writing(r#"answer "ilk\\son""#).as_deref(), Some("ilk\\son"));
        assert_eq!(writing(r#"type 2 "sır""#), None);
        assert_eq!(writing("tap 1\nanswer \"erken\""), None);
    }

    #[test]
    fn a_log_hears_the_kind_of_a_line_and_nothing_of_it() {
        for (line, expected) in [("type 6 \"süt al\"", "type"), ("  tap \"Ali\"", "tap"), ("scroll sideways", "scroll"), ("close all", "close"), ("Ali şunu yazdı: gel", "talk"), ("", "talk")] {
            assert_eq!(kind(line), expected, "{line}");
        }
    }

    #[test]
    fn a_text_may_go_over_several_lines() {
        for (line, expected) in [("type 6 \"süt", true), ("type \"Not\" \"süt", true), ("type 6 \"süt\"", false), ("type 6 \"5\\\" vida", true), ("type 6 \"5\\\" vida\"", false), ("type 3 \"5\" vida\"", false), ("type \"Not\" \"", true), ("remind \"Süt al\" \"", true), ("type 6 \"", true), ("tap \"Ali", false), ("done", false)] {
            assert_eq!(is_unfinished(line), expected, "{line}");
        }
        assert_eq!(parse("type 6 \"süt\nekmek\""), Ok(Action::Type(Aim::Number(6), "süt\nekmek".into())));
    }

    #[test]
    fn whom_a_plan_is_about_is_settled_while_it_is_made() {
        let plan = parse("schedule \"daily 08:00\" \"{Ali}'ye günaydın yaz\"").expect("a plan");
        assert_eq!(plan.people(), ["Ali"]);
        let settled = Action::Schedule { when: "daily 08:00".into(), task: "Ali Kaya'ye günaydın yaz".into() };
        assert_eq!(plan.with_people(|_| "Ali Kaya".to_owned()), settled);
    }

    #[test]
    fn lines_are_read() {
        let name = |text: &str| Aim::Name(text.into());
        for (line, expected) in [
            ("tap 12", Action::Tap(Aim::Number(12))),
            ("tap \"Hakkında\"", Action::Tap(name("Hakkında"))),
            ("type 3 \"Ahmet \\\"Can\\\"\"", Action::Type(Aim::Number(3), "Ahmet \"Can\"".into())),
            ("set 3 0", Action::Set(Aim::Number(3), "0".into())),
            ("fill 3 \"Mercan Market\" \"parola\"", Action::Fill(Aim::Number(3), "Mercan Market".into(), "parola".into())),
            ("type \"Ara\" \"pil\"", Action::Type(name("Ara"), "pil".into())),
            ("type 3 \"Yarınki \"Toplantı\" iptal, \\\"Yemek\\\" \"kaldı\"\"", Action::Type(Aim::Number(3), "Yarınki \"Toplantı\" iptal, \"Yemek\" \"kaldı\"".into())),
            ("schedule \"daily 08:00\" \"Ali'ye \"günaydın\" yaz\"", Action::Schedule { when: "daily 08:00".into(), task: "Ali'ye \"günaydın\" yaz".into() }),
            ("web \"\"Dune\" filmi kaçta\"", Action::Web("\"Dune\" filmi kaçta".into())),
            ("web =", Action::Web("=".into())),
            ("done \"Saat\" ", Action::Done("Saat".into())),
            ("set \"Wi-Fi\" 0", Action::Set(name("Wi-Fi"), "0".into())),
            ("set 7 \"0\"", Action::Set(Aim::Number(7), "0".into())),
            ("open \"Ayarlar\" at \"prefs:root=General\"", Action::Open { app: "Ayarlar".into(), link: Some("prefs:root=General".into()) }),
            ("open \"Saat\"", Action::Open { app: "Saat".into(), link: None }),
            ("open \"WhatsApp\" at \"whatsapp://send?phone={Ayşe}&text=Filmin adı \"Dune\", yarın gidelim\"", Action::Open { app: "WhatsApp".into(), link: Some("whatsapp://send?phone={Ayşe}&text=Filmin adı \"Dune\", yarın gidelim".into()) }),
            ("find \"App Store\" \"Duolingo\"", Action::Find { app: "App Store".into(), words: "Duolingo".into() }),
            ("answer value of \"iOS Sürümü\"", Action::AnswerValue("iOS Sürümü".into())),
            ("answer \"27.2\"", Action::Answer("27.2".into())),
            ("touch 500, 120", Action::Touch(500, 120)),
            ("schedule \"daily 08:00\" \"Hava nasıl?\"", Action::Schedule { when: "daily 08:00".into(), task: "Hava nasıl?".into() }),
            ("unschedule 2", Action::Unschedule(2)),
            ("pause_plan 2", Action::PausePlan { id: 2, is_paused: true }),
            ("resume_plan 2", Action::PausePlan { id: 2, is_paused: false }),
            ("timer 600", Action::Order("timer".into(), vec!["600".into()])),
            ("event \"Dişçi\" \"2026-12-25 15:00\"", Action::Order("event".into(), vec!["Dişçi".into(), "2026-12-25 15:00".into()])),
            ("part 1 \"hava\" in \"Hava Durumu\" gives tahmin", Action::Part("part 1 \"hava\" in \"Hava Durumu\" gives tahmin".into())),
            ("keep guests \"Ali\" \"Ayşe\"", Action::Keep("guests".into(), vec!["Ali".into(), "Ayşe".into()])),
            ("keep saat value of \"Başlangıç\"", Action::KeepValue("saat".into(), "Başlangıç".into())),
            ("need login \"Trendyol'a giriş yap\"", Action::Need(Need::Login, "Trendyol'a giriş yap".into())),
            ("need code", Action::Need(Need::Code, String::new())),
            ("scroll down", Action::Scroll(Direction::Down)),
            ("read down 3", Action::ReadOn(Direction::Down, 3)),
            ("read up", Action::ReadOn(Direction::Up, 5)),
            ("read down 400", Action::ReadOn(Direction::Down, 100)),
            ("picture", Action::Picture),
            ("picture down", Action::PictureOn(5)),
            ("picture down 400", Action::PictureOn(20)),
            ("done tamam", Action::Done("tamam".into())),
        ] {
            assert_eq!(parse(line), Ok(expected), "{line}");
        }
    }

    #[test]
    fn whoever_answers_twice_in_one_line_means_the_second_answer() {
        // Claude on the benchmark, 2026-12-30: it counted once more and wrote the whole report again, right behind the first
        assert_eq!(parse("answer \"They disagree on six of seven.\\n\\n## Doors\"answer \"They disagree on all seven.\\n\\n## Doors\""), Ok(Action::Answer("They disagree on all seven.\n\n## Doors".into())));
        // one that only quotes something is one
        assert_eq!(parse("answer \"He wrote \\\"answer \\\" on it\""), Ok(Action::Answer("He wrote \"answer \" on it".into())));
    }

    #[test]
    fn a_step_right_behind_a_sentence_is_a_step() {
        for (line, step) in [
            ("Film listeni Anımsatıcılar'da okuyorum.open \"Anımsatıcılar\"", "open \"Anımsatıcılar\""),
            ("Elif'e yazıyorum.find \"WhatsApp\" \"{Elif}\"", "find \"WhatsApp\" \"{Elif}\""),
            ("Sesli komutlar açık kalacak, diğerini kapatıyorum.set 3 \"0\"", "set 3 \"0\""),
            ("Ayarlar listesi kısmen görünüyor; aşağı kaydırıyorum.scroll down", "scroll down"),
            ("Düğme yanıt vermedi; konuma dokunuyorum.touch 500 850", "touch 500 850"),
            ("Saat 7.30'da başlıyor!answer \"7.30'da. Sonra tap 5\"", "answer \"7.30'da. Sonra tap 5\""),
            ("Özet hazır:answer \"## Fatura\n- 84,30 €\"", "answer \"## Fatura\n- 84,30 €\""),
        ] {
            assert_eq!(unglued(line), Some(step), "{line}");
        }
        assert_eq!(parse(unglued("Özet hazır:answer \"## Fatura\n- 84,30 €\"").expect("a step")), Ok(Action::Answer("## Fatura\n- 84,30 €".into())));
        // a step, a sentence that only speaks of one, a sentence after another, a step the model made up, a web address
        for line in ["tap 3", "Şimdi 3'e dokunacağım.", "Tamam. wait for it", "Bitti.Sonra bakarım", "Başka yollarla deniyorum.simgeler", "kuzeyhaber.fi'deki haberi açıyorum", "Açıyorum.open Saat"] {
            assert_eq!(unglued(line), None, "{line}");
        }
    }

    #[test]
    fn the_opening_of_a_long_answer_is_known_before_its_end() {
        let written = "answer \"Faturan **84,30 €**, son gün 9 Ocak.\\nÖdenmedi.\\n\\n## Ayrıntı\\n- Dönem: Ar";
        assert_eq!(opening(written).as_deref(), Some("Faturan **84,30 €**, son gün 9 Ocak. Ödenmedi."));
        assert_eq!(opening(&format!("look\nÖzet hazır.{written}")).as_deref(), Some("Faturan **84,30 €**, son gün 9 Ocak. Ödenmedi."));
        assert_eq!(opening("answer \"\\\"Dune\\\" bu akşam.\\n\\n## Seanslar").as_deref(), Some("\"Dune\" bu akşam."));
        // not yet, a short one, one that is over, and other lines
        for written in ["answer \"Faturan 84,30 €, son gün", "answer \"Faturan 84,30 €.\"", "answer \"Kısa.\\n\\n## Uzun\"", "answer \"Kısa.\\n\\n## Uzun\"\n", "type 3 \"Bir.\\n\\nİki", "\\n\\n"] {
            assert_eq!(opening(written), None, "{written}");
        }
    }

    #[test]
    fn help_takes_only_a_short_name_and_a_question() {
        assert_eq!(parse(r#"help "New York City" "rooms""#), Ok(Action::Help("New York City".into(), "rooms".into())));
        for line in [r#"help "*" "rooms""#, r#"help "A B C D" "rooms""#, r#"help "A" """#, r#"help "A" tap "Send""#, r#"help "A" "rooms" done"#] {
            assert!(parse(line).is_err(), "{line}");
        }
    }

    #[test]
    fn anything_else_is_refused() {
        for line in ["tap", "tap now", "scroll left", "I will tap 3", "type 3 no quotes", "set 7", "set 7 off", "set 3 to 1", "touch 2000 1", "open Saat", "keep saat", "keep \"15:00\""] {
            assert!(parse(line).is_err(), "{line}");
        }
        // who forgot the quotes meant to do something, who explains himself did not
        assert!(matches!(parse("need the two icons; scroll down."), Err(Unreadable::Talk(_))));
        assert!(matches!(parse("open Saat"), Err(Unreadable::Action(_))) && matches!(parse("The owner asked for Apple Music."), Err(Unreadable::Talk(_))));
    }
}
