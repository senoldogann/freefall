//! Habits: what was done once and worked runs again without a model, also with other names in it.
//!
//! A habit is what the owner says with a star for each part that changes, "App Store'da * sayfasını aç", and the lines
//! to carry out, where `*1` stands for what the first star was. Its steps pass the same rules as any other step.

use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};

use super::links;
use super::words::fold;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Habit {
    pub pattern: String,
    pub lines: Vec<String>,
    /// How often in a row it did not work.
    pub failed: u32,
    pub last: DateTime,
}

/// A habit that failed this often in a row is forgotten.
const MOST_FAILURES: u32 = 2;
const MOST_HABITS: usize = 400;
/// A star that stands for more words than this has swallowed a second request.
const LONGEST_STAR: usize = 12;
const LONGEST_NAME: usize = 4;

/// A word without its case ending, which Turkish hangs on names with an apostrophe.
#[derive(Debug, Clone, PartialEq)]
struct Word {
    /// As it was said, with its ending.
    whole: String,
    said: String,
    plain: String,
    case: Option<Case>,
}

/// The endings change with the sound of the word they hang on: 'yi in "Spotify'yi" is 'u in "YouTube'u".
#[derive(Debug, Clone, PartialEq)]
enum Case {
    Object,
    To,
    At,
    From,
    Of,
    With,
    Other(String),
}

fn case(ending: &str) -> Case {
    match ending {
        "i" | "u" | "yi" | "yu" | "ni" | "nu" => Case::Object,
        "e" | "a" | "ye" | "ya" | "ne" | "na" => Case::To,
        "de" | "da" | "te" | "ta" | "nde" | "nda" => Case::At,
        "den" | "dan" | "ten" | "tan" | "nden" | "ndan" => Case::From,
        "in" | "un" | "nin" | "nun" => Case::Of,
        "le" | "la" | "yle" | "yla" => Case::With,
        other => Case::Other(other.to_owned()),
    }
}

/// A word without an ending that is written into it, as in "istasyonunu" and "eczaneyi". Only a pattern that expects the
/// ending asks for this, because "Ankara" does not end in one.
fn without(word: &str, case: &Case) -> Option<String> {
    let letters: Vec<char> = word.chars().collect();
    let is_vowel = |at: usize| letters.get(at).is_some_and(|c| "aeıioöuüAEIİOÖUÜ".contains(*c));
    let ends_in = |endings: &[&str]| {
        let plain = fold(&word.to_lowercase());
        endings.iter().find(|ending| plain.trim_end().ends_with(*ending)).map(|ending| ending.chars().count())
    };
    let cut = |count: usize| (letters.len() >= count + 2).then(|| letters[..letters.len() - count].iter().collect::<String>());
    // after a vowel stands a helping letter: eczane-y-i, or after a possessive istasyonu-n-u
    let (long, short): (&[&str], &[&str]) = match case {
        Case::Object => (&["yi", "yu", "ni", "nu"], &["i", "u"]),
        Case::To => (&["ye", "ya", "ne", "na"], &["e", "a"]),
        Case::At => (&["nde", "nda"], &["de", "da", "te", "ta"]),
        Case::From => (&["nden", "ndan"], &["den", "dan", "ten", "tan"]),
        _ => return None,
    };
    if let Some(count) = ends_in(long)
        && letters.len() > count
        && is_vowel(letters.len() - count - 1)
    {
        return cut(count);
    }
    cut(ends_in(short)?)
}

/// Say nothing about what is wanted.
const COURTESIES: [&str; 14] = ["lutfen", "hadi", "hemen", "simdi", "bana", "acaba", "freefall", "hey", "misin", "misiniz", "sey", "ee", "bi", "canim"];

fn words(text: &str) -> Vec<Word> {
    let word = |piece: &str| {
        let said = piece.trim_matches(|c: char| ".,!?;:…\"“”()".contains(c));
        let (base, ending) = said.split_once(['\'', '’', '‘', '`']).map_or((said, None), |(base, ending)| (base, Some(ending)));
        // names are written with capitals inside, but are one word
        let plain = |text: &str| fold(&text.to_lowercase()).trim().to_owned();
        (!said.is_empty()).then(|| Word { whole: said.to_owned(), said: base.to_owned(), plain: plain(base), case: ending.map(|ending| case(&plain(ending))) })
    };
    text.split_whitespace().filter_map(word).filter(|word| !COURTESIES.contains(&word.plain.as_str())).collect()
}

/// Words that begin another request or take the first one back.
fn is_turn(word: &Word) -> bool {
    ["ve", "sonra", "ama", "yok", "hayir", "degil", "pardon", "ardindan"].contains(&word.plain.as_str())
}

/// What a star stands for.
#[derive(Debug, Clone, PartialEq)]
struct Star {
    text: String,
    /// "Ali'nin önerdiği oyun" is a part of a sentence and nothing one could look up under that name.
    is_name: bool,
}

/// What the stars of `pattern` stand for in `said`, if it is the same request.
fn matches(pattern: &[Word], said: &[Word]) -> Option<Vec<Star>> {
    let Some((first, rest)) = pattern.split_first() else { return said.is_empty().then(Vec::new) };
    if first.said != "*" {
        let (word, left) = said.split_first()?;
        return if word.plain == first.plain && word.case == first.case { matches(rest, left) } else { None };
    }
    let try_with = |ending: fn(&Word, &Word) -> Option<String>| {
        (1..=said.len().min(LONGEST_STAR)).find_map(|length| {
            let (part, left) = said.split_at(length);
            let (last, before) = part.split_last()?;
            let end = ending(last, first)?;
            if part.iter().any(is_turn) {
                return None;
            }
            let mut stars = matches(rest, left)?;
            let text = before.iter().map(|word| word.whole.as_str()).chain([end.as_str()]).collect::<Vec<_>>().join(" ");
            stars.insert(0, Star { text, is_name: length <= LONGEST_NAME && before.iter().all(|word| word.case.is_none()) });
            Some(stars)
        })
    };
    // the ending of the last word belongs to the pattern; where it stands after an apostrophe it is certain
    try_with(|last, star| (last.case == star.case).then(|| last.said.clone()))
        .or_else(|| try_with(|last, star| if last.case.is_none() { without(&last.said, star.case.as_ref()?) } else { None }))
}

/// Whether two patterns are for the same requests, however they are written.
fn is_same(a: &str, b: &str) -> bool {
    let bare = |text: &str| words(text).into_iter().map(|word| (word.said == "*", word.plain, word.case)).collect::<Vec<_>>();
    bare(a) == bare(b)
}

/// How much of a pattern is said word for word. Of two that fit, the one that knows more words is meant.
fn weight(pattern: &[Word]) -> usize {
    pattern.iter().filter(|word| word.said != "*").count()
}

/// How many words of a pattern have to be said as they are.
pub fn literal_words(pattern: &str) -> usize {
    weight(&words(pattern))
}

/// Only what is written may be any text; what is searched for or pressed has to be a name.
fn makes_sense(lines: &[String], stars: &[Star]) -> bool {
    stars.iter().enumerate().all(|(index, star)| star.is_name || !lines.iter().any(|line| line.contains(&format!("*{}", index + 1)) && !is_text(line)))
}

fn is_text(line: &str) -> bool {
    ["type ", "expect ", "done "].iter().any(|verb| line.starts_with(verb))
}

fn fill(line: &str, stars: &[Star]) -> String {
    let (start, link) = line.split_at(line.find(" at \"").unwrap_or(line.len()));
    let in_link = |text: String| stars.iter().enumerate().rev().fold(text, |text, (index, star)| text.replace(&format!("*{}", index + 1), &links::encoded(&star.text)));
    let quoted = |star: &Star| star.text.replace('\\', "\\\\").replace('"', "\\\"");
    // from the last to the first, so that *1 is not found in *12
    let start = stars.iter().enumerate().rev().fold(start.to_owned(), |text, (index, star)| text.replace(&format!("*{}", index + 1), &quoted(star)));
    start + &in_link(link.to_owned())
}

/// The pattern that fits what the owner said, and its lines with his words in them.
pub fn recall(habits: &[Habit], said: &str) -> Option<(String, Vec<String>)> {
    let said = words(said);
    let fits = habits.iter().filter_map(|habit| {
        let pattern = words(&habit.pattern);
        matches(&pattern, &said).filter(|stars| makes_sense(&habit.lines, stars)).map(|stars| (weight(&pattern), habit, stars))
    });
    let (_, habit, stars) = fits.max_by_key(|(weight, habit, _)| (*weight, habit.last))?;
    Some((habit.pattern.clone(), habit.lines.iter().map(|line| fill(line, &stars)).collect()))
}

/// The app somebody wants open if he says nothing else: "Spotify'ı aç", "Spotify uygulamasını aç".
pub fn app_to_open(said: &str) -> Option<String> {
    let said = words(said);
    ["* uygulamasını aç", "*'i aç", "* aç"].iter().find_map(|pattern| matches(&words(pattern), &said)?.pop()).filter(|star| star.is_name).map(|star| star.text)
}

/// Whether the owner says that the last thing was not what he meant.
pub fn is_correction(said: &str) -> bool {
    let said = fold(said);
    [" yanlis ", " oyle degil ", " o degil ", " bu degil ", " onu demedim "].iter().any(|words| said.contains(words)) || said.starts_with(" hayir ")
}

/// The habits with a new one, which takes the place of an older one for the same request.
pub fn learned(habits: &[Habit], pattern: &str, lines: Vec<String>, now: DateTime) -> Vec<Habit> {
    let mut kept: Vec<Habit> = habits.iter().filter(|habit| !is_same(&habit.pattern, pattern)).cloned().collect();
    kept.sort_by_key(|habit| std::cmp::Reverse(habit.last));
    kept.truncate(MOST_HABITS - 1);
    kept.push(Habit { pattern: pattern.to_owned(), lines, failed: 0, last: now });
    kept
}

/// The habits after one of them was used.
pub fn used(habits: &[Habit], pattern: &str, has_worked: bool, now: DateTime) -> Vec<Habit> {
    let after = |habit: &Habit| match habit.pattern == pattern {
        true if has_worked => Habit { failed: 0, last: now, ..habit.clone() },
        true => Habit { failed: habit.failed + 1, ..habit.clone() },
        false => habit.clone(),
    };
    habits.iter().map(after).filter(|habit| habit.failed < MOST_FAILURES).collect()
}

pub fn forgotten(habits: &[Habit], pattern: &str) -> Vec<Habit> {
    habits.iter().filter(|habit| habit.pattern != pattern).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn habit(pattern: &str, lines: &[&str]) -> Habit {
        Habit { pattern: pattern.into(), lines: lines.iter().map(|line| (*line).to_owned()).collect(), failed: 0, last: DateTime::default() }
    }

    fn book() -> Vec<Habit> {
        vec![
            habit("App Store'da * sayfasını aç", &["find \"App Store\" \"*1\"", "tap \"*1\"", "done \"*1 sayfası açık.\""]),
            habit("Ekran kaç dakikada kilitleniyor", &["open \"Ayarlar\" at \"prefs:root=DISPLAY\"", "answer value of \"Otomatik Kilit\""]),
            habit("WhatsApp'tan *'ye * yaz", &["find \"WhatsApp\" \"*1\"", "tap \"*1\"", "type \"Mesaj\" \"*2\"", "tap \"Gönder\""]),
            habit("*'i aç", &["open \"*1\""]),
            habit("Spotify'ı aç", &["open \"Spotify\"", "tap \"Oynat\""]),
        ]
    }

    #[test]
    fn the_same_request_is_known_with_other_names_in_it() {
        let first = |said: &str| recall(&book(), said).map(|(_, lines)| lines[0].clone());
        assert_eq!(first("app store'da Duolingo sayfasını aç").as_deref(), Some("find \"App Store\" \"Duolingo\""));
        assert_eq!(first("Lütfen App Store'da Google Haritalar sayfasını aç.").as_deref(), Some("find \"App Store\" \"Google Haritalar\""));
        assert_eq!(first("ekran kaç dakikada kilitleniyor?").as_deref(), Some("open \"Ayarlar\" at \"prefs:root=DISPLAY\""));
        // 'yi, 'u and 'ı are one ending
        assert_eq!(first("YouTube'u aç").as_deref(), Some("open \"YouTube\""));
        assert_eq!(first("Trendyol'u aç").as_deref(), Some("open \"Trendyol\""));
        // the pattern that knows more of the words is meant
        assert_eq!(recall(&book(), "Spotify'ı aç").map(|(_, lines)| lines.len()), Some(2));
    }

    #[test]
    fn opening_an_app_needs_no_lesson() {
        for (said, app) in [("Spotify'ı aç", Some("Spotify")), ("Google Haritalar uygulamasını aç", Some("Google Haritalar")), ("WhatsApp aç lütfen", Some("WhatsApp")), ("Ayarları aç", Some("Ayarlar")), ("Kamerayı aç", Some("Kamera")), ("Spotify'ı aç ve çal", None), ("Alarmı kapat", None), ("App Store'da Duolingo sayfasını aç", None)] {
            assert_eq!(app_to_open(said).as_deref(), app, "{said}");
        }
        assert!(is_correction("Hayır o değil, diğeri") && is_correction("yanlış sayfa") && !is_correction("Yanlışlıkla sildiğim notu bul"));
    }

    #[test]
    fn two_stars_are_kept_apart_by_their_endings() {
        let lines = recall(&book(), "WhatsApp'tan Ali'ye geç kalacağım yaz").map(|(_, lines)| lines).unwrap_or_default();
        assert_eq!(lines, ["find \"WhatsApp\" \"Ali\"", "tap \"Ali\"", "type \"Mesaj\" \"geç kalacağım\"", "tap \"Gönder\""]);
        let lines = recall(&book(), "WhatsApp'tan Ayşe Teyze'ye \"tamam\" yaz").map(|(_, lines)| lines).unwrap_or_default();
        assert_eq!(lines[0], "find \"WhatsApp\" \"Ayşe Teyze\"");
        // endings inside a message belong to it, endings inside a name mean that it is none
        let lines = recall(&book(), "WhatsApp'tan Ali'ye Ayşe'yi aradım birazdan Ankara'dan çıkıyoruz yaz").map(|(_, lines)| lines).unwrap_or_default();
        assert_eq!(lines[2], "type \"Mesaj\" \"Ayşe'yi aradım birazdan Ankara'dan çıkıyoruz\"");
        assert_eq!(recall(&book(), "App Store'da Ali'nin önerdiği oyunun sayfasını aç"), None);
    }

    #[test]
    fn endings_come_off_where_the_pattern_has_them() {
        for (word, case, bare) in [
            ("istasyonunu", Case::Object, "istasyonu"),
            ("havalimanını", Case::Object, "havalimanı"),
            ("eczaneyi", Case::Object, "eczane"),
            ("videosunu", Case::Object, "videosu"),
            ("oteli", Case::Object, "otel"),
            ("istasyonuna", Case::To, "istasyonu"),
            ("markete", Case::To, "market"),
            ("sayfasında", Case::At, "sayfası"),
            ("mutfakta", Case::At, "mutfak"),
            ("listesinden", Case::From, "listesi"),
        ] {
            assert_eq!(without(word, &case).as_deref(), Some(bare), "{word}");
        }
        let book = [habit("Haritalar'da *'yi göster", &["find \"Harita\" \"*1\""])];
        let line = |said: &str| recall(&book, said).map(|(_, lines)| lines[0].clone());
        assert_eq!(line("Haritalar'da Helsinki havalimanını göster").as_deref(), Some("find \"Harita\" \"Helsinki havalimanı\""));
        assert_eq!(line("Haritalar'da Kız Kulesi'ni göster").as_deref(), Some("find \"Harita\" \"Kız Kulesi\""));
        let link = [habit("Haritalar'da *'yi göster", &["open \"Harita\" at \"maps://?q=*1\""])];
        assert_eq!(recall(&link, "Haritalar'da Kız Kulesi'ni göster").map(|(_, lines)| lines[0].clone()).as_deref(), Some("open \"Harita\" at \"maps://?q=K%C4%B1z%20Kulesi\""));
        assert_eq!(line("Haritalar'da en yakın eczaneyi göster").as_deref(), Some("find \"Harita\" \"en yakın eczane\""));
    }

    #[test]
    fn anything_more_or_else_is_another_request() {
        for said in [
            "App Store'da Duolingo sayfasını aç ve indir",
            "App Store'da Duolingo'nun sayfasını aç",
            "App Store'da sayfasını aç",
            "YouTube'u aç sonra kapat",
            "YouTube'dan aç",
            "App Store'da Duolingo yok Spotify sayfasını aç",
            "",
        ] {
            assert_eq!(recall(&book(), said), None, "{said}");
        }
    }

    #[test]
    fn what_the_owner_says_cannot_end_a_line_early() {
        let lines = recall(&[habit("* ara", &["find \"Safari\" \"*1\""])], "a\"b\\ ara").map(|(_, lines)| lines).unwrap_or_default();
        assert_eq!(lines, ["find \"Safari\" \"a\\\"b\\\\\""]);
    }

    #[test]
    fn a_habit_that_stops_working_is_forgotten() {
        let now = DateTime::default();
        let book = book();
        let once = used(&book, "*'i aç", false, now);
        assert_eq!(once.len(), book.len());
        assert_eq!(used(&once, "*'i aç", false, now).len(), book.len() - 1);
        let again = used(&used(&once, "*'i aç", true, now), "*'i aç", false, now);
        assert_eq!(again.len(), book.len());
        assert_eq!(forgotten(&book, "*'i aç").len(), book.len() - 1);
        // the same request learned anew takes the old one's place
        assert_eq!(learned(&book, "app store'da * sayfasını aç", vec!["look".into()], now).len(), book.len());
    }
}
