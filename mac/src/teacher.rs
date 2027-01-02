//! Turns a task that worked into a habit, while nobody waits for it.

use crate::agent::{Outcome, Report};
use crate::brain::{Brain, BrainError, Thinker};
use crate::core::action::{self, Action, Aim};
use crate::core::fact::{self, Fact, Name};
use crate::core::habit::{self, Habit};
use crate::core::lesson::{self, Nothing};
use crate::core::{links, precedent, prompt};
use crate::core::catalog::Catalog;
use crate::memory;
use crate::core::rephrase;
use crate::core::words::fold;

pub const MODEL: &str = "claude-sonnet-5-6";

pub const TEACHER: &str = r#"An agent operates an iPhone for its owner by lines such as open "App", open "App" at "link", find "App" "words", tap "Name", type "Field" "text", set "Name" "value", enter, scroll down, read down 5, back, home, expect "text", look, answer value of "Name", done "text". You turn something it has just done into a habit, so that it does the same kind of request at once the next time, without thinking.

You get what the owner said, the lines that worked, what came of it, and the last page. Answer with nothing but
when "what the owner said, with * for each part that he will change from time to time"
followed by the lines, or with the one word no.

- Write the shortest way that works on any day: names as they stand on the pages, no detours, no numbers of items. Leave out a page that was left again with back or home, and whatever was only opened before find or a link went elsewhere. Leave out scrolling to a name, the phone does that by itself. Add no step that is not among the lines.
- *1 in a line is what the first star stood for, *2 the second, without its ending. The ending of a star stands in the pattern after an apostrophe, whether it was written with one or not: "Spotify'ı aç" and "istasyonunu göster" are "*'yi aç" and "*'yi göster", with *1 = Spotify and *1 = istasyonu. The endings are 'yi, 'ye, 'de, 'den, 'nin; a star without one stands before a word it has no ending for, as in "* sayfasını aç" or "* ara".
- A person in braces stays in braces, because the phone looks up whom he means every time: tap "{Ali}" becomes tap "{*1}".
- Everything the owner would change next time has to be a star: names, words to search for, the text of a message. If that is not possible, answer no. But if the owner did not say in which app, the words that tell it stay: "Depolama sayfasını aç" has no star, because other pages are not in the settings.
- Where the next step depends on what is on the page that day, such as which result is the nearest, stop there with look.
- A question whose answer stands on the page as the value next to a name ends with answer value of "Name". If the answer has to be put together, end with look.
- Otherwise end with done and a few words in Turkish, with stars where names were.
- Answer no if the request makes sense only together with what was said before, if it was about something that happens once, or if the way was found by trying and you are not sure of it.

For example, "App Store'da Duolingo sayfasını aç" becomes
when "App Store'da * sayfasını aç"
find "App Store" "*1"
tap "*1"
done "*1 sayfası açık.""#;

const REPHRASER: &str = r#"A phone does what its owner says in spoken Turkish. You get one request it knows, as a pattern in which * stands for a part that changes, and the steps it takes. Write how else he would ask for exactly the same thing in everyday speech, so that it is understood without thinking.

- One pattern a line, 12 at most, the most likely first, nothing else. If there is none, answer no.
- As many stars as in the pattern, in the same order, because the first star stays the first. The ending of a star stands after an apostrophe: *'yi, *'ye, *'de, *'den.
- Every name in the pattern has to be in yours: the app, a person, a thing. Never leave out the app if he said it.
- Change the words, one line for each: other verbs that ask for the same (çal, oynat, aç, başlat; göster, bul, aç, git), other nouns or none (sayfa, sayfası, profil), the everyday name of an app (Haritalar'da, haritada), another question (kaç dakikada, ne zaman, ne kadar sürede). The order of the words, *'yi instead of *, and Spotify'dan instead of Spotify'da are known already: leave those out.
- It must not fit anything else he could want. What asks for another action, for more or for less, does not belong here.
- Where a star is a message to somebody, use diye right after it: "*'ye * diye mesaj at"."#;

/// How a pattern for one of them looks.
pub(crate) const FOR_ONE: &str = r#"as in "Elif'e * yaz""#;

/// Asks how else the owner may ask for what a habit does. Only what is the same for certain is given back.
pub async fn rephrase(thinker: &Thinker, pattern: &str, lines: &[String]) -> Result<Vec<String>, BrainError> {
    let mut teacher = Brain::start(&thinker.with_claude(MODEL), REPHRASER);
    teacher.ask(&format!("The pattern: {pattern}\nThe steps:\n{}", lines.join("\n")), None).await?;
    let mut proposals = Vec::new();
    while let Some(line) = teacher.next_line().await? {
        proposals.push(line.trim().trim_start_matches("- ").trim_matches('"').to_owned());
    }
    Ok(rephrase::sound(pattern, lines, &proposals))
}

/// Said of a way of which only the beginning can be the same the next time, or he misses the rest of it and learns nothing.
const UNTIL_A_LOOK: &str = "\nThe rest is thought about anew each time, whoever does that has the request before him. Only the way there is to be learned, so end with look, too.";

/// What can be taught from a finished report, before a thought is spent on it.
pub struct Ready {
    pub way: Vec<String>,
    pub is_cut: bool,
    pub result: String,
    pub page: String,
}

/// The part of teaching that hangs on neither a service nor a habit store.
pub fn ready(said: &str, report: &Report, is_telling: bool, is_elsewhere: bool) -> Result<Ready, Nothing> {
    let result = match &report.outcome {
        Outcome::Done(text) | Outcome::Answer(text) => text.clone(),
        _ => return Err(Nothing::Unfinished),
    };
    if is_telling {
        return Err(Nothing::Telling);
    }
    if is_elsewhere || lesson::is_to_an_unsaid_place(&report.way, said) {
        return Err(Nothing::Elsewhere);
    }
    let lesson::Stretch { lines: way, is_cut } = lesson::stretch(&report.way, report.gap)?;
    Ok(Ready { way, is_cut, result, page: report.page.clone() })
}

/// `None`: how it ended says nothing about the way. He may have wanted something else in the middle of it.
pub fn has_helped(outcome: &Outcome, thoughts: usize) -> Option<bool> {
    match outcome {
        Outcome::Done(_) => Some(thoughts < precedent::LONG),
        Outcome::Failed(_) => Some(false),
        Outcome::Answer(_) | Outcome::Stopped | Outcome::Parts(_) | Outcome::Needs(_) => None,
    }
}

/// The lines of a long request that ended well, for one like it, or in one word why they are not kept. `None`: it was not one of these. `approved`: whom he agreed
/// to write to, `heard`: what he had heard just before.
pub fn way_to_keep(said: &str, report: &Report, approved: &[String], heard: Option<&str>, catalog: &Catalog) -> Option<Result<Vec<String>, &'static str>> {
    if !matches!(report.outcome, Outcome::Done(_)) || report.thoughts < precedent::LONG {
        return None;
    }
    let is_about_before = lesson::is_to_an_unsaid_place(&report.way, said) || heard.is_some_and(|heard| lesson::is_about(&report.way, heard, said));
    Some(match () {
        () if !approved.is_empty() => Err("to somebody"),
        () if report.gap.is_some() => Err("nobody saw all of it"),
        () if memory::is_telling(said) || is_about_before => Err("about something else"),
        () => precedent::kept(said, &report.way, catalog),
    })
}

/// What is known about a finished task.
pub struct Finished<'a> {
    pub said: &'a str,
    /// As far as it can be the same the next time.
    pub way: &'a [String],
    pub result: &'a str,
    pub page: &'a str,
    /// Whom and what he calls otherwise than the phone does.
    pub names: &'a [Name],
    /// What is known about whoever or whatever he speaks of.
    pub facts: &'a [Fact],
}

/// Asks for a habit: its pattern and its lines, or why there is none to be had.
pub async fn learn(thinker: &Thinker, task: &Finished<'_>) -> Result<Result<(String, Vec<String>), Nothing>, BrainError> {
    let mut teacher = Brain::start(&thinker.with_claude(MODEL), &prompt::told(TEACHER));
    let way = task.way.join("\n");
    let names: String = task.names.iter().filter(|name| fact::says(task.said, &name.said)).map(|name| format!("\nBy \"{}\" he means \"{}\"; a star stands for that name in the lines.", name.said, name.means)).collect();
    // only what can have been the reason, or he becomes too careful
    let is_reason = |fact: &&Fact| habit::is_for_one(std::slice::from_ref(*fact), task.said, "", task.way);
    let known: String = task.facts.iter().filter(is_reason).map(|fact| format!("\nRemembered, and why it went this way: {} For others the way is another one, so whoever that is about is no star and stays in the pattern as the owner said him, {}.", fact.text, prompt::told(FOR_ONE))).collect();
    let rest = if lesson::ends_open(task.way) { UNTIL_A_LOOK } else { "" };
    let message = format!("The owner said: {}{names}{known}\nThese lines worked:\n{way}{rest}\nIt ended with: {}\nThe last page:\n<screen>\n{}\n</screen>", task.said, task.result, prompt::disarm(task.page));
    teacher.ask(&message, None).await?;
    let mut lines = Vec::new();
    while let Some(line) = teacher.next_line().await? {
        lines.push(line);
    }
    Ok(read(&lines, task))
}

/// Asks for a habit and puts it where it belongs among the habits it may replace.
pub async fn lesson(thinker: &Thinker, said: &str, names: &[Name], facts: &[Fact], ready: &Ready, broken: Option<&Habit>) -> Result<Result<(String, lesson::Stretch), Nothing>, BrainError> {
    if broken.is_some_and(|broken| habit::was_only_held_up(broken, said, names, &ready.way)) {
        return Ok(Err(Nothing::Worse));
    }
    let learned = learn(thinker, &Finished { said, way: &ready.way, result: &ready.result, page: &ready.page, names, facts }).await?;
    Ok(learned.and_then(|(pattern, lines)| {
        let pattern = habit::place(broken, said, names, &pattern, &lines)?;
        Ok((pattern, lesson::Stretch { lines, is_cut: ready.is_cut }))
    }))
}

/// A habit is taken only if it fits the very request it came from, leads to the very steps that worked, and every line of
/// it can be carried out.
fn read(answer: &[String], task: &Finished) -> Result<(String, Vec<String>), Nothing> {
    let (first, lines) = answer.split_first().ok_or(Nothing::Declined)?;
    let pattern = first.trim().strip_prefix("when").ok_or(Nothing::Declined)?.trim().trim_matches('"').to_owned();
    // after a look somebody else decides
    let until = lines.iter().position(|line| line.trim() == "look").map_or(lines.len(), |at| at + 1);
    let lines: Vec<String> = lines[..until].iter().map(|line| line.trim().to_owned()).collect();
    // whoever is shown only the beginning of a way must not say that it is done
    let lines = if lesson::ends_open(task.way) { lesson::to_be_read(&lines) } else { lines };
    if lines.iter().all(|line| line == "look") || habit::literal_words(&pattern) == 0 || !lines.iter().all(|line| is_sound(line.as_str())) {
        return Err(Nothing::Unreadable);
    }
    // the ending of a star is easily forgotten; the right one is the one that leads to what was done
    let with_endings = ["'yi", "'ye", "'de", "'den", "'nin"].map(|ending| pattern.replacen("* ", &format!("*{ending} "), 1));
    let pattern = std::iter::once(pattern).chain(with_endings).find(|pattern| does_the_same(pattern, &lines, task)).ok_or(Nothing::Unproven)?;
    let lines = up_to_new_texts(&pattern, lines, task);
    match () {
        () if habit::is_for_one(task.facts, task.said, &pattern, &lines) => Err(Nothing::ForOne),
        () if habit::is_too_wide(&pattern, &lines) => Err(Nothing::TooWide),
        () => Ok((pattern, lines)),
    }
}

/// What was thought up for this one time does not have to be kept: the next time somebody thinks of another text there.
fn up_to_new_texts(pattern: &str, lines: Vec<String>, task: &Finished) -> Vec<String> {
    match habit::tried(pattern, &lines, task.said, task.names) {
        Some(filled) if filled.len() <= lines.len() && filled.last().is_some_and(|line| line == "look") => lines[..filled.len() - 1].iter().cloned().chain(["look".to_owned()]).collect(),
        _ => lines,
    }
}

fn is_sound(line: &str) -> bool {
    match action::parse(line) {
        Ok(Action::Tap(Aim::Number(_)) | Action::Hold(Aim::Number(_)) | Action::Type(Aim::Number(_), _) | Action::Set(Aim::Number(_), _)) => false,
        Ok(Action::Touch(..) | Action::Fail(_) | Action::Schedule { .. } | Action::Unschedule(_) | Action::PausePlan { .. }) | Err(_) => false,
        // what he agrees to with his face belongs to one request
        Ok(Action::Fill(..)) => false,
        // a job is never the same twice
        Ok(Action::Part(_) | Action::Keep(..) | Action::KeepValue(..) | Action::Need(..)) => false,
        Ok(_) => true,
    }
}

/// What a line does to the phone. What it only reads or says can do no harm.
#[derive(Default)]
struct Deed {
    app: Option<String>,
    /// Looked for, written or gone to by a link.
    words: Option<String>,
    /// What it presses or sets.
    control: Option<String>,
}

fn deed(line: &str) -> Deed {
    let name = |aim: Aim| if let Aim::Name(name) = aim { Some(fold(&name)) } else { None };
    match action::parse(line) {
        Ok(Action::Open { app, link }) => Deed { app: Some(app), words: link.map(|link| fold(&links::readable(&link))), control: None },
        Ok(Action::Find { app, words }) => Deed { app: Some(app), words: Some(fold(&words)), control: None },
        Ok(Action::Type(_, words)) => Deed { words: Some(fold(&words)), ..Deed::default() },
        Ok(Action::Tap(aim) | Action::Hold(aim) | Action::Set(aim, _)) => Deed { control: name(aim), ..Deed::default() },
        Ok(Action::Deed(_)) => Deed { control: Some(fold(line)), ..Deed::default() },
        _ => Deed::default(),
    }
}

/// Whether the habit, asked with the owner's own words, goes to the apps, looks for and writes the words and presses the
/// controls that worked, and nothing else. A page that talks to the teacher can add no step to a habit.
fn does_the_same(pattern: &str, lines: &[String], task: &Finished) -> bool {
    let Some(filled) = habit::tried(pattern, lines, task.said, task.names) else { return false };
    let known: Vec<Deed> = task.way.iter().map(|line| deed(line)).collect();
    // it may have been in the app already, which the owner names or the last page shows
    let is_app = |app: &String| known.iter().filter_map(|deed| deed.app.as_ref()).any(|other| fold(other) == fold(app)) || fact::says(task.said, app) || task.page.starts_with(&format!("app \"{app}\""));
    let is_known = |line: &String| {
        let Deed { app, words, control } = deed(line);
        app.is_none_or(|app| is_app(&app))
            && words.is_none_or(|words| known.iter().any(|deed| deed.words.as_ref() == Some(&words)))
            // "Duolingo" is short for "Duolingo: Dil Dersleri"
            && control.is_none_or(|control| known.iter().filter_map(|deed| deed.control.as_ref()).any(|other| other.contains(&control)))
    };
    // whoever was looked up in the contacts is looked up the next time as well
    let people = |line: &String| action::parse(line).map(|action| action.people()).unwrap_or_default();
    let is_looked_up = |line: &String| {
        let Deed { words, control, .. } = deed(line);
        let is_same = |known: &&String| {
            let known = deed(known);
            (words.is_some() && known.words == words) || (control.is_some() && known.control == control)
        };
        // all of them, where one line speaks of two
        task.way.iter().filter(is_same).all(|known| people(known).len() <= people(line).len())
    };
    filled.iter().all(is_known) && filled.iter().all(is_looked_up) && !filled.iter().any(|line| line.contains("*1") || line.contains("*2") || line.contains("*3"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;

    #[test]
    fn a_way_helped_if_little_had_to_be_thought() {
        let done = || Outcome::Done(String::new());
        assert_eq!((has_helped(&done(), 5), has_helped(&done(), 6), has_helped(&Outcome::Failed(String::new()), 1), has_helped(&Outcome::Stopped, 1)), (Some(true), Some(false), Some(false), None));
    }

    #[test]
    fn only_sound_habits_are_taken() {
        let list = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
        let (said, way) = ("App Store'da Duolingo sayfasını aç", list(&["find \"App Store\" \"Duolingo\"", "tap \"Duolingo: Dil Dersleri\" (chosen after looking at the page)", "done \"Açık.\""]));
        let taken = |answer: &[&str]| read(&list(answer), &Finished { said, way: &way, result: "Açık.", page: "app \"App Store\"", names: &[], facts: &[] });
        let good = ["when \"App Store'da * sayfasını aç\"", "find \"App Store\" \"*1\"", "tap \"*1\"", "done \"*1 sayfası açık.\""];
        assert_eq!(taken(&good).map(|(pattern, lines)| (pattern, lines.len())), Ok(("App Store'da * sayfasını aç".into(), 3)));
        assert_eq!(taken(&[good[0], good[1], "look", good[3]]).map(|(_, lines)| lines.len()), Ok(2));
        for bad in [
            &[][..],
            &["no"],
            &[good[0]],
            &[good[0], "tap 13"],
            &[good[0], "I would open the page"],
            &[good[0], "tap \"*2\""],
            &["when \"Spotify'da * aç\"", "tap \"*1\""],
            &["when \"*\"", "find \"Safari\" \"*1\""],
            // this is not what was searched for
            &[good[0], "find \"App Store\" \"*1 indir\""],
            // nor was this pressed, whatever a page says
            &[good[0], good[1], good[2], "tap \"Al\""],
            &[good[0], "open \"Safari\" at \"https://duolingo-app.example/?app=*1\"", good[2]],
            &[good[0], "open \"Safari\"", good[1]],
            &[good[0], good[1], "uninstall \"*1\""],
        ] {
            assert!(taken(bad).is_err(), "{bad:?}");
        }
        // of a way that ended with something new each time only the beginning is known, whatever he says of its end
        let open = list(&["find \"App Store\" \"Duolingo\"", "look"]);
        let learned = read(&list(&[good[0], good[1], "done \"*1 takvime eklendi.\""]), &Finished { said, way: &open, result: "Ekledim.", page: "", names: &[], facts: &[] });
        assert_eq!(learned.map(|(_, lines)| lines), Ok(list(&[good[1], "look"])));
        // the ending that was forgotten is found again
        let way = list(&["find \"Harita\" \"Helsinki katedrali\"", "done \"Açık.\""]);
        let task = Finished { said: "Haritalar'da Helsinki katedralini göster", way: &way, result: "Açık.", page: "", names: &[], facts: &[] };
        let learned = read(&list(&["when \"Haritalar'da * göster\"", "find \"Harita\" \"*1\"", "done \"*1 açık.\""]), &task);
        assert_eq!(learned.map(|(pattern, _)| pattern).as_deref(), Ok("Haritalar'da *'yi göster"));
    }

    #[test]
    fn an_english_habit_is_taken_only_if_it_does_what_was_done() {
        let list = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
        let way = list(&["find \"App Store\" \"Duolingo\"", "tap \"Duolingo\"", "done \"The page is open.\""]);
        Language::English.within(|| {
            let taken = |pattern: &str, lines: &[&str]| {
                let answer: Vec<String> = [format!("when \"{pattern}\"")].into_iter().chain(list(lines)).collect();
                read(&answer, &Finished { said: "open the Duolingo page in the App Store", way: &way, result: "Open.", page: "app \"App Store\"", names: &[], facts: &[] }).map(|(pattern, _)| pattern)
            };
            let lines = ["find \"App Store\" \"*1\"", "tap \"*1\"", "done \"The *1 page is open.\""];
            assert_eq!(taken("open the * page in the App Store", &lines).as_deref(), Ok("open the * page in the App Store"));
            // "the" would be searched for, too
            assert_eq!(taken("open * page in the App Store", &lines), Err(Nothing::Unproven));
            assert_eq!(taken("show the * page in the App Store", &lines), Err(Nothing::Unproven));
        });
    }

    #[test]
    fn somebody_with_another_name_on_the_phone_is_a_star_like_everybody() {
        let list = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
        let way = list(&["find \"WhatsApp\" \"Fatma Hanım\"", "tap \"Fatma Hanım\"", "type \"Mesaj\" \"geliyorum\"", "tap \"Gönder\""]);
        let names = [Name { said: "annem".into(), means: "Fatma Hanım".into() }];
        let answer = list(&["when \"WhatsApp'tan *'ye * yaz\"", "find \"WhatsApp\" \"*1\"", "tap \"*1\"", "type \"Mesaj\" \"*2\"", "tap \"Gönder\""]);
        let learned = |names: &[Name]| read(&answer, &Finished { said: "WhatsApp'tan anneme geliyorum yaz", way: &way, result: "Yazdım.", page: "", names, facts: &[] });
        assert_eq!(learned(&names).map(|(_, lines)| lines.len()), Ok(4));
        assert_eq!(learned(&[]), Err(Nothing::Unproven));
    }

    #[test]
    fn what_is_right_for_one_is_not_done_for_all() {
        let list = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
        let new = |text: &str| fact::New { text: text.into(), slot: None, name: None, quote: String::new(), source: fact::Source::Said, until: None, is_on_purpose: true, asked: Vec::new() };
        let facts = fact::learned(&fact::Memory::default(), &new("Kardeşin Elif'e Instagram'dan yazılıyor."), jiff::civil::Date::default()).facts;
        let way = list(&["find \"Instagram\" \"Elif\"", "tap \"Elif\"", "type \"Mesaj\" \"geliyorum\"", "tap \"Gönder\""]);
        let learned = |said: &str, answer: &[&str]| read(&list(answer), &Finished { said, way: &way, result: "Yazdım.", page: "", names: &[], facts: &facts }).map(|(pattern, _)| pattern);
        let for_all = ["find \"Instagram\" \"*1\"", "tap \"*1\"", "type \"Mesaj\" \"*2\"", "tap \"Gönder\""];
        let for_her = ["find \"Instagram\" \"Elif\"", "tap \"Elif\"", "type \"Mesaj\" \"*1\"", "tap \"Gönder\""];
        assert_eq!(learned("Elif'e geliyorum yaz", &[&["when \"*'ye * yaz\""], &for_all[..]].concat()), Err(Nothing::ForOne));
        assert_eq!(learned("Elif'e geliyorum yaz", &[&["when \"Elif'e * yaz\""], &for_her[..]].concat()).as_deref(), Ok("Elif'e * yaz"));
        // where he said it himself it is the same for everybody
        assert_eq!(learned("Instagram'dan Elif'e geliyorum yaz", &[&["when \"Instagram'dan *'ye * yaz\""], &for_all[..]].concat()).as_deref(), Ok("Instagram'dan *'ye * yaz"));
    }
}
