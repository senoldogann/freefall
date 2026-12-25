//! Turns a task that worked into a habit, while nobody waits for it.

use crate::brain::{Brain, BrainError};
use crate::core::action::{self, Action, Aim};
use crate::core::fact::{self, Fact, Name};
use crate::core::habit;
use crate::core::links;
use crate::core::words::fold;

pub const MODEL: &str = "claude-sonnet-5-6";

pub const TEACHER: &str = r#"An agent operates an iPhone for its owner by lines such as open "App", open "App" at "link", find "App" "words", tap "Name", type "Field" "text", set "Name" "value", enter, scroll down, back, home, expect "text", look, answer value of "Name", done "text". You turn something it has just done into a habit, so that it does the same kind of request at once the next time, without thinking.

You get what the owner said, the lines that worked, what came of it, and the last page. Answer with nothing but
when "what the owner said, with * for each part that he will change from time to time"
followed by the lines, or with the one word no.

- Write the shortest way that works on any day: names as they stand on the pages, no detours, no numbers of items.
- *1 in a line is what the first star stood for, *2 the second, without its ending. The ending of a star stands in the pattern after an apostrophe, whether it was written with one or not: "Spotify'ı aç" and "istasyonunu göster" are "*'yi aç" and "*'yi göster", with *1 = Spotify and *1 = istasyonu. The endings are 'yi, 'ye, 'de, 'den; a star without one stands before a word it has no ending for, as in "* sayfasını aç" or "* ara".
- Everything the owner would change next time has to be a star: names, words to search for, the text of a message. If that is not possible, answer no.
- What is remembered about somebody may be why it went this way. If so, he is no star and stays in the pattern as the owner said him, because for others the way is another one: "Elif'e * yaz" for Elif, who is always written to in Instagram.
- Where the next step depends on what is on the page that day, such as which result is the nearest, stop there with look.
- A question whose answer stands on the page as the value next to a name ends with answer value of "Name". If the answer has to be put together, end with look.
- Otherwise end with done and a few words in Turkish, with stars where names were.
- Answer no if the request makes sense only together with what was said before, if it was about something that happens once, or if the way was found by trying and you are not sure of it.

For example, "App Store'da Duolingo sayfasını aç" becomes
when "App Store'da * sayfasını aç"
find "App Store" "*1"
tap "*1"
done "*1 sayfası açık.""#;

/// What is known about a finished task.
pub struct Finished<'a> {
    pub said: &'a str,
    pub way: &'a [String],
    pub result: &'a str,
    pub page: &'a str,
    /// Whom and what he calls otherwise than the phone does.
    pub names: &'a [Name],
    /// What is known about whoever or whatever he named.
    pub facts: &'a [Fact],
}

/// Asks for a habit. `None` if there is none to be had.
pub async fn learn(task: &Finished<'_>) -> Result<Option<(String, Vec<String>)>, BrainError> {
    let mut teacher = Brain::start(MODEL, TEACHER)?;
    let way = straight(task.way).join("\n");
    let names: String = task.names.iter().filter(|name| fact::says(task.said, &name.said)).map(|name| format!("\nBy \"{}\" he means \"{}\"; a star stands for that name in the lines.", name.said, name.means)).collect();
    let known: String = task.facts.iter().map(|fact| format!("\nRemembered: {}", fact.text)).collect();
    let message = format!("The owner said: {}{names}{known}\nThese lines worked:\n{way}\nIt ended with: {}\nThe last page:\n<screen>\n{}\n</screen>", task.said, task.result, task.page);
    teacher.ask(&message, None).await?;
    let mut lines = Vec::new();
    while let Some(line) = teacher.next_line().await? {
        lines.push(line);
    }
    Ok(read(&lines, task))
}

/// A look that led to nothing but "done" only made sure, which the next time nobody has to do.
fn straight(way: &[String]) -> Vec<String> {
    let follows_done = |at: usize| way.get(at + 1).is_some_and(|line| line.starts_with("done"));
    way.iter().enumerate().filter(|(at, line)| line.trim() != "look" || !follows_done(*at)).map(|(_, line)| line.clone()).collect()
}

/// A habit is taken only if it fits the very request it came from, leads to the very steps that worked, and every line of
/// it can be carried out.
fn read(answer: &[String], task: &Finished) -> Option<(String, Vec<String>)> {
    let (first, lines) = answer.split_first()?;
    let pattern = first.trim().strip_prefix("when")?.trim().trim_matches('"').to_owned();
    // after a look somebody else decides
    let until = lines.iter().position(|line| line.trim() == "look").map_or(lines.len(), |at| at + 1);
    let lines: Vec<String> = lines[..until].iter().map(|line| line.trim().to_owned()).collect();
    if lines.is_empty() || habit::literal_words(&pattern) == 0 || !lines.iter().all(|line| is_sound(line.as_str())) {
        return None;
    }
    // the ending of a star is easily forgotten; the right one is the one that leads to what was done
    let with_endings = ["'yi", "'ye", "'de", "'den"].map(|ending| pattern.replacen("* ", &format!("*{ending} "), 1));
    let pattern = std::iter::once(pattern).chain(with_endings).find(|pattern| does_the_same(pattern, &lines, task))?;
    (!is_for_all(&pattern, &lines, task)).then_some((pattern, lines))
}

/// Whether it would do for everybody what is right for somebody he named: go to Instagram, because that is where Elif is
/// written to, although he did not say so.
fn is_for_all(pattern: &str, lines: &[String], task: &Finished) -> bool {
    task.facts.iter().any(|fact| {
        let (said, unsaid): (Vec<String>, Vec<String>) = fact::mentions(fact).into_iter().partition(|word| fact::says(task.said, word));
        let is_why = unsaid.iter().any(|word| lines.iter().any(|line| fact::says(&links::readable(line), word)));
        is_why && said.iter().any(|word| !fact::says(pattern, word))
    })
}

fn is_sound(line: &str) -> bool {
    match action::parse(line) {
        Ok(Action::Tap(Aim::Number(_)) | Action::Hold(Aim::Number(_)) | Action::Type(Aim::Number(_), _) | Action::Set(Aim::Number(_), _)) => false,
        Ok(Action::Touch(..) | Action::Fail(_) | Action::Schedule { .. } | Action::Unschedule(_)) | Err(_) => false,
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
        _ => Deed::default(),
    }
}

/// Whether the habit, asked with the owner's own words, goes to the apps, looks for and writes the words and presses the
/// controls that worked, and nothing else. A page that talks to the teacher can add no step to a habit.
fn does_the_same(pattern: &str, lines: &[String], task: &Finished) -> bool {
    let trial = habit::learned(&[], pattern, lines.to_vec(), jiff::civil::DateTime::default());
    let Some((_, filled)) = habit::recall(&trial, task.said, task.names) else { return false };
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
    filled.iter().all(is_known) && !filled.iter().any(|line| line.contains("*1") || line.contains("*2") || line.contains("*3"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_only_to_make_sure_is_not_learned() {
        let way = |lines: &[&str]| straight(&lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>());
        assert_eq!(way(&["open \"Harita\"", "look", "done \"Açık.\""]), ["open \"Harita\"", "done \"Açık.\""]);
        assert_eq!(way(&["find \"Harita\" \"eczane\"", "look", "tap \"X\"", "done \"Açık.\""]).len(), 4);
    }

    #[test]
    fn only_sound_habits_are_taken() {
        let list = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
        let (said, way) = ("App Store'da Duolingo sayfasını aç", list(&["find \"App Store\" \"Duolingo\"", "tap \"Duolingo: Dil Dersleri\" (chosen after looking at the page)", "done \"Açık.\""]));
        let taken = |answer: &[&str]| read(&list(answer), &Finished { said, way: &way, result: "Açık.", page: "app \"App Store\"", names: &[], facts: &[] });
        let good = ["when \"App Store'da * sayfasını aç\"", "find \"App Store\" \"*1\"", "tap \"*1\"", "done \"*1 sayfası açık.\""];
        assert_eq!(taken(&good).map(|(pattern, lines)| (pattern, lines.len())), Some(("App Store'da * sayfasını aç".into(), 3)));
        assert_eq!(taken(&[good[0], good[1], "look", good[3]]).map(|(_, lines)| lines.len()), Some(2));
        for bad in [
            &["no"][..],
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
        ] {
            assert_eq!(taken(bad), None, "{bad:?}");
        }
        // the ending that was forgotten is found again
        let way = list(&["find \"Harita\" \"Helsinki katedrali\"", "done \"Açık.\""]);
        let task = Finished { said: "Haritalar'da Helsinki katedralini göster", way: &way, result: "Açık.", page: "", names: &[], facts: &[] };
        let learned = read(&list(&["when \"Haritalar'da * göster\"", "find \"Harita\" \"*1\"", "done \"*1 açık.\""]), &task);
        assert_eq!(learned.map(|(pattern, _)| pattern).as_deref(), Some("Haritalar'da *'yi göster"));
    }

    #[test]
    fn somebody_with_another_name_on_the_phone_is_a_star_like_everybody() {
        let list = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
        let way = list(&["find \"WhatsApp\" \"Fatma Hanım\"", "tap \"Fatma Hanım\"", "type \"Mesaj\" \"geliyorum\"", "tap \"Gönder\""]);
        let names = [Name { said: "annem".into(), means: "Fatma Hanım".into() }];
        let answer = list(&["when \"WhatsApp'tan *'ye * yaz\"", "find \"WhatsApp\" \"*1\"", "tap \"*1\"", "type \"Mesaj\" \"*2\"", "tap \"Gönder\""]);
        let learned = |names: &[Name]| read(&answer, &Finished { said: "WhatsApp'tan anneme geliyorum yaz", way: &way, result: "Yazdım.", page: "", names, facts: &[] });
        assert_eq!(learned(&names).map(|(_, lines)| lines.len()), Some(4));
        assert_eq!(learned(&[]), None);
    }

    #[test]
    fn what_is_right_for_one_is_not_done_for_all() {
        let list = |lines: &[&str]| lines.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>();
        let new = |text: &str| fact::New { text: text.into(), slot: None, name: None, quote: String::new(), source: fact::Source::Said, until: None, is_on_purpose: true };
        let facts = fact::learned(&fact::Memory::default(), &new("Kardeşin Elif'e Instagram'dan yazılıyor."), jiff::civil::Date::default()).facts;
        let way = list(&["find \"Instagram\" \"Elif\"", "tap \"Elif\"", "type \"Mesaj\" \"geliyorum\"", "tap \"Gönder\""]);
        let learned = |said: &str, answer: &[&str]| read(&list(answer), &Finished { said, way: &way, result: "Yazdım.", page: "", names: &[], facts: &facts }).map(|(pattern, _)| pattern);
        let for_all = ["find \"Instagram\" \"*1\"", "tap \"*1\"", "type \"Mesaj\" \"*2\"", "tap \"Gönder\""];
        let for_her = ["find \"Instagram\" \"Elif\"", "tap \"Elif\"", "type \"Mesaj\" \"*1\"", "tap \"Gönder\""];
        assert_eq!(learned("Elif'e geliyorum yaz", &[&["when \"*'ye * yaz\""], &for_all[..]].concat()), None);
        assert_eq!(learned("Elif'e geliyorum yaz", &[&["when \"Elif'e * yaz\""], &for_her[..]].concat()).as_deref(), Some("Elif'e * yaz"));
        // where he said it himself it is the same for everybody
        assert_eq!(learned("Instagram'dan Elif'e geliyorum yaz", &[&["when \"Instagram'dan *'ye * yaz\""], &for_all[..]].concat()).as_deref(), Some("Instagram'dan *'ye * yaz"));
    }
}
