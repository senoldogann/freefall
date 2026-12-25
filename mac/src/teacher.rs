//! Turns a task that worked into a habit, while nobody waits for it.

use crate::brain::{Brain, BrainError};
use crate::core::action::{self, Action, Aim};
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
}

/// Asks for a habit. `None` if there is none to be had.
pub async fn learn(task: &Finished<'_>) -> Result<Option<(String, Vec<String>)>, BrainError> {
    let mut teacher = Brain::start(MODEL, TEACHER)?;
    let way = straight(task.way).join("\n");
    let message = format!("The owner said: {}\nThese lines worked:\n{way}\nIt ended with: {}\nThe last page:\n<screen>\n{}\n</screen>", task.said, task.result, task.page);
    teacher.ask(&message, None).await?;
    let mut lines = Vec::new();
    while let Some(line) = teacher.next_line().await? {
        lines.push(line);
    }
    Ok(read(&lines, task.said, task.way))
}

/// A look that led to nothing but "done" only made sure, which the next time nobody has to do.
fn straight(way: &[String]) -> Vec<String> {
    let follows_done = |at: usize| way.get(at + 1).is_some_and(|line| line.starts_with("done"));
    way.iter().enumerate().filter(|(at, line)| line.trim() != "look" || !follows_done(*at)).map(|(_, line)| line.clone()).collect()
}

/// A habit is taken only if it fits the very request it came from, leads to the very steps that worked, and every line of
/// it can be carried out.
fn read(answer: &[String], said: &str, way: &[String]) -> Option<(String, Vec<String>)> {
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
    let pattern = std::iter::once(pattern).chain(with_endings).find(|pattern| does_the_same(pattern, &lines, said, way))?;
    Some((pattern, lines))
}

fn is_sound(line: &str) -> bool {
    match action::parse(line) {
        Ok(Action::Tap(Aim::Number(_)) | Action::Hold(Aim::Number(_)) | Action::Type(Aim::Number(_), _) | Action::Set(Aim::Number(_), _)) => false,
        Ok(Action::Touch(..) | Action::Fail(_) | Action::Schedule { .. } | Action::Unschedule(_)) | Err(_) => false,
        // a job is never the same twice
        Ok(Action::Part(_) | Action::Keep(..) | Action::KeepValue(..) | Action::Need(..)) => false,
        Ok(_) => true,
    }
}

/// Whether the habit, asked with the owner's own words, looks for and writes just what worked.
fn does_the_same(pattern: &str, lines: &[String], said: &str, way: &[String]) -> bool {
    let trial = habit::learned(&[], pattern, lines.to_vec(), jiff::civil::DateTime::default());
    let Some((_, filled)) = habit::recall(&trial, said) else { return false };
    let words = |line: &str| match action::parse(line) {
        Ok(Action::Find { words, .. } | Action::Type(_, words)) => Some(fold(&words)),
        Ok(Action::Open { link: Some(link), .. }) => Some(fold(&links::readable(&link))),
        _ => None,
    };
    let known: Vec<String> = way.iter().filter_map(|line| words(line)).collect();
    let is_known = |line: &String| words(line).is_none_or(|words| known.contains(&words));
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
        let (said, way) = ("App Store'da Duolingo sayfasını aç", list(&["find \"App Store\" \"Duolingo\"", "tap \"Duolingo\"", "done \"Açık.\""]));
        let taken = |answer: &[&str]| read(&list(answer), said, &way);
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
        ] {
            assert_eq!(taken(bad), None, "{bad:?}");
        }
        // the ending that was forgotten is found again
        let way = list(&["find \"Harita\" \"Helsinki katedrali\"", "done \"Açık.\""]);
        let learned = read(&list(&["when \"Haritalar'da * göster\"", "find \"Harita\" \"*1\"", "done \"*1 açık.\""]), "Haritalar'da Helsinki katedralini göster", &way);
        assert_eq!(learned.map(|(pattern, _)| pattern).as_deref(), Some("Haritalar'da *'yi göster"));
    }
}
