//! Habits: what was done once and worked runs again without a model, also with other names in it and in a politer form.
//!
//! A habit is what the owner says with a star for each part that changes, "App Store'da * sayfasını aç", and the lines
//! to carry out, where `*1` stands for what the first star was. Its steps pass the same rules as any other step.
//! Somebody the owner calls "annem" is looked up under the name the phone has for her. What he has told wins over a habit.

use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};

use super::action::{self, Action};
use super::endings;
use super::fact::{self, Fact, Name, Traces};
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
    /// He asks for it, "açar mısın", instead of telling somebody to do it.
    is_asked: bool,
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
const COURTESIES: [&str; 12] = ["lutfen", "hadi", "hemen", "simdi", "bana", "acaba", "freefall", "hey", "sey", "ee", "bi", "canim"];
/// Make a question of the word before them.
const ASKING: [&str; 4] = ["misin", "misiniz", "musun", "musunuz"];

/// The words that say what is wanted. "Mısın" is a part of the word before it only at the end; elsewhere it is a name or
/// stands in what is dictated.
fn words(text: &str) -> Vec<Word> {
    let word = |piece: &str| {
        let said = piece.trim_matches(|c: char| ".,!?;:…\"“”()".contains(c));
        let (base, ending) = said.split_once(['\'', '’', '‘', '`']).map_or((said, None), |(base, ending)| (base, Some(ending)));
        // names are written with capitals inside, but are one word
        let plain = |text: &str| fold(&text.to_lowercase()).trim().to_owned();
        (!said.is_empty()).then(|| Word { whole: said.to_owned(), said: base.to_owned(), plain: plain(base), case: ending.map(|ending| case(&plain(ending))), is_asked: false })
    };
    let words: Vec<Word> = text.split_whitespace().filter_map(word).filter(|word| !COURTESIES.contains(&word.plain.as_str())).collect();
    match &words[..] {
        [before @ .., order, asking] if asking.case.is_none() && ASKING.contains(&asking.plain.as_str()) => {
            let both = |word: &str| format!("{word} {}", asking.whole);
            before.iter().cloned().chain([Word { whole: both(&order.whole), said: both(&order.said), is_asked: true, ..order.clone() }]).collect()
        }
        _ => words,
    }
}

/// Whether two words are the same however they are written. Dictation often leaves the apostrophe out: "Whatsapptan".
fn is_same_word(a: &Word, b: &Word) -> bool {
    let letters = |word: &Word| fold(&word.whole.to_lowercase().replace(['\'', '’', '‘', '`'], ""));
    match (a.is_asked, b.is_asked) {
        (true, false) => a.case == b.case && endings::is_asking_for(&a.plain, &b.plain),
        (false, true) => a.case == b.case && endings::is_asking_for(&b.plain, &a.plain),
        _ => (a.plain == b.plain && a.case == b.case) || (a.case.is_some() != b.case.is_some() && letters(a) == letters(b)),
    }
}

/// Words that begin another request or take the first one back.
fn is_turn(word: &Word) -> bool {
    ["ve", "sonra", "ama", "yok", "hayir", "degil", "pardon", "ardindan"].contains(&word.plain.as_str())
}

/// What people have a phone do, besides what `ENDINGS` finds.
const ORDERS: [&str; 55] = [
    "ac", "al", "ara", "at", "azalt", "baglan", "bak", "baslat", "begen", "birak", "bul", "cal", "cek", "cevir", "cik", "cikar", "de", "dokun", "don", "duraklat", "duzelt", "et", "gec", "gel", "gir", "git", "gonder", "goster",
    "hallet", "hatirlat", "ilet", "kal", "kapat", "katil", "kaydet", "kis", "kisalt", "koy", "kullan", "kur", "oku", "ol", "oynat", "paylas", "reddet", "sec", "sil", "sor", "tara", "tasi", "tut", "ver", "yap", "yaz", "yukselt",
];

/// "Ekle", "oluştur" and "indir" are orders as well, and after "kapatıp", "bitince" and "izlerken" comes what is to be done then.
const ENDINGS: [&str; 13] = ["ken", "le", "la", "dir", "dur", "tir", "tur", "ip", "up", "inca", "ince", "unca", "unce"];

/// Whether a word may order something, or forbid it as "yazma" does. A few others are taken for orders, too, "arabayla".
fn is_order(word: &Word) -> bool {
    let plain = word.plain.as_str();
    let stem = plain.strip_suffix("ma").or_else(|| plain.strip_suffix("me")).unwrap_or(plain);
    ORDERS.contains(&stem) || ENDINGS.iter().any(|ending| stem.ends_with(ending)) || ASKING.contains(&plain) || word.is_asked
}

/// What a star stands for.
#[derive(Debug, Clone, PartialEq)]
struct Star {
    text: String,
    words: Vec<Word>,
    /// The pattern says what happens to it, as in "*'ye yaz". Without that it is a title or something to search for.
    has_case: bool,
}

/// What the stars of `pattern` stand for in `said`, if it is the same request.
fn matches(pattern: &[Word], said: &[Word]) -> Option<Vec<Star>> {
    let Some((first, rest)) = pattern.split_first() else { return said.is_empty().then(Vec::new) };
    if first.said != "*" {
        let (word, left) = said.split_first()?;
        return if is_same_word(word, first) { matches(rest, left) } else { None };
    }
    let try_with = |ending: fn(&Word, &Word) -> Option<String>| {
        (1..=said.len().min(LONGEST_STAR)).find_map(|length| {
            let (part, left) = said.split_at(length);
            let (last, before) = part.split_last()?;
            let end = ending(last, first)?;
            let mut stars = matches(rest, left)?;
            let text = before.iter().map(|word| word.whole.as_str()).chain([end.as_str()]).collect::<Vec<_>>().join(" ");
            stars.insert(0, Star { text, words: part.to_vec(), has_case: first.case.is_some() });
            Some(stars)
        })
    };
    // the ending of the last word belongs to the pattern; where it stands after an apostrophe it is certain
    try_with(|last, star| (last.case == star.case).then(|| last.said.clone()))
        .or_else(|| try_with(|last, star| if last.case.is_none() { without(&last.said, star.case.as_ref()?) } else { None }))
}

/// Whether two patterns are for the same requests, however they are written.
fn is_same(a: &str, b: &str) -> bool {
    let (a, b) = (words(a), words(b));
    a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| (a.said == "*") == (b.said == "*") && is_same_word(a, b))
}

/// How much of a pattern is said word for word. Of two that fit, the one that knows more words is meant.
fn weight(pattern: &[Word]) -> usize {
    pattern.iter().filter(|word| word.said != "*").count()
}

/// How many words of a pattern have to be said as they are.
pub fn literal_words(pattern: &str) -> usize {
    weight(&words(pattern))
}

fn has_turn(star: &Star) -> bool {
    star.words.iter().any(is_turn)
}

/// "Ali'nin önerdiği oyun" is a part of a sentence and nothing one could look up under that name.
fn is_one_thing(star: &Star) -> bool {
    !has_turn(star) && star.words.split_last().is_some_and(|(_, before)| before.iter().all(|word| word.case.is_none()))
}

fn is_name(star: &Star) -> bool {
    star.words.len() <= LONGEST_NAME && is_one_thing(star)
}

/// What points at something on the phone: "izlediğim", "sekmeler arasında", "önceki aramamda", "geçen haftaki".
const POINTING: [&str; 10] = ["igim", "ugum", "nda", "nde", "mda", "mde", "daki", "deki", "taki", "teki"];

/// "Evde ekmek nasıl yapılır kolay tarif" is no name, but can be searched for. "Bu sayfada geçen telefon numarası"
/// and "geçen gün izlediğim şu video" cannot.
fn is_search(star: &Star) -> bool {
    let points = |word: &Word| ["bu", "su", "o", "son", "burada", "buradaki"].contains(&word.plain.as_str()) || POINTING.iter().any(|ending| word.plain.ends_with(ending));
    is_name(star) || (is_one_thing(star) && !star.words.iter().any(|word| is_order(word) || points(word)))
}

/// Whether each star is something that the lines can do that with: what is written may be any text of one sentence, what is
/// pressed or opened has to be a name.
fn makes_sense(lines: &[String], stars: &[Star]) -> bool {
    stars.iter().enumerate().all(|(index, star)| {
        let others: Vec<&String> = lines.iter().filter(|line| line.contains(&format!("*{}", index + 1)) && !is_text(line)).collect();
        if others.is_empty() {
            !has_turn(star)
        } else if others.iter().all(|line| line.starts_with("find ")) {
            is_search(star)
        } else {
            is_name(star)
        }
    })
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

/// Whoever wants something played means a song of that name and not his mother.
const WORKS: [&str; 6] = ["cal", "oynat", "izle", "dinle", "indir", "yukle"];

/// The stars as the phone calls them, where a line looks for them and does not only say or write them.
fn on_the_phone(pattern: &[Word], lines: &[String], stars: &[Star], names: &[Name]) -> Vec<Star> {
    let is_work = pattern.iter().any(|word| WORKS.contains(&word.plain.as_str()));
    let is_looked_up = |index: usize| lines.iter().any(|line| line.contains(&format!("*{}", index + 1)) && !is_text(line));
    let renamed = |(index, star): (usize, &Star)| match fact::meant(names, &star.text) {
        Some(means) if star.has_case && !is_work && is_looked_up(index) => Star { text: means.to_owned(), ..star.clone() },
        _ => star.clone(),
    };
    stars.iter().enumerate().map(renamed).collect()
}

/// Text for somebody says what the owner said; only a name on its own is typed to look it up.
fn is_dictated(line: &str) -> bool {
    line.starts_with("type ") && !line.rsplit('"').nth(1).is_some_and(|text| text.strip_prefix('*').is_some_and(|number| number.chars().all(|c| c.is_ascii_digit())))
}

/// The pattern that fits what the owner said, and its lines with his words in them. `names` are those he uses for
/// somebody or something that is called otherwise on the phone.
pub fn recall(habits: &[Habit], said: &str, names: &[Name]) -> Option<(String, Vec<String>)> {
    let said = words(said);
    let fits = habits.iter().filter_map(|habit| {
        let pattern = words(&habit.pattern);
        matches(&pattern, &said).filter(|stars| makes_sense(&habit.lines, stars)).map(|stars| (weight(&pattern), habit, on_the_phone(&pattern, &habit.lines, &stars, names), stars))
    });
    let (_, habit, known, stars) = fits.max_by_key(|(weight, habit, ..)| (*weight, habit.last))?;
    Some((habit.pattern.clone(), habit.lines.iter().map(|line| fill(line, if is_dictated(line) { &stars } else { &known })).collect()))
}

/// The app somebody wants open if he says nothing else: "Spotify'ı aç", "Spotify uygulamasını aç".
pub fn app_to_open(said: &str) -> Option<String> {
    let said = words(said);
    ["* uygulamasını aç", "*'i aç", "* aç"].iter().find_map(|pattern| matches(&words(pattern), &said)?.pop()).filter(is_name).map(|star| star.text)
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

/// The habits that know nothing of what is gone. One that goes to Spotify for "müzik aç" has that from a fact; one for
/// "Spotify'da * çal" has it from the owner's own words.
pub fn untouched(habits: &[Habit], traces: &Traces) -> Vec<Habit> {
    let does = |habit: &Habit, word: &str| habit.lines.iter().any(|line| fact::says(&links::readable(line), word));
    let knows = |habit: &Habit| {
        traces.names.iter().any(|name| fact::says(&habit.pattern, name) || does(habit, name))
            || traces.things.iter().any(|thing| !fact::says(&habit.pattern, thing) && does(habit, thing))
    };
    habits.iter().filter(|habit| !knows(habit)).cloned().collect()
}

/// All that these lines do, as people write it.
fn readable(lines: &[String]) -> String {
    lines.iter().map(|line| links::readable(line)).collect::<Vec<_>>().join(" ")
}

/// The habits without those that something new has overtaken. "Müzik aç" opened Apple's app until he said that it is
/// Spotify.
pub fn up_to_date(habits: &[Habit], new: &Fact) -> Vec<Habit> {
    let is_overtaken = |habit: &Habit| fact::is_about(new, &endings::words(&habit.pattern)) && !fact::is_heeded(new, &habit.pattern, &readable(&habit.lines));
    habits.iter().filter(|habit| !is_overtaken(habit)).cloned().collect()
}

/// Whether he says himself in which app it is to be done. Then it does not matter what is known.
fn is_told_where(said: &str, lines: &[String]) -> bool {
    lines.iter().any(|line| matches!(action::parse(line), Ok(Action::Open { app, .. } | Action::Find { app, .. }) if fact::says(said, &app)))
}

/// Whether a habit does for somebody what is only right for others: "*'ye * yaz" goes to WhatsApp, and Elif is written to
/// in Instagram.
pub fn is_wrong_for(facts: &[Fact], said: &str, pattern: &str, lines: &[String]) -> bool {
    let done = readable(lines);
    let is_ignored = |fact: &Fact| fact::is_same_deed(fact, said) && fact::unsaid(fact, said, pattern).is_some_and(|unsaid| !unsaid.iter().any(|word| fact::says(&done, word)));
    !is_told_where(said, lines) && facts.iter().any(is_ignored)
}

/// Whether a habit would do for everybody what is right for somebody he named.
pub fn is_for_one(facts: &[Fact], said: &str, pattern: &str, lines: &[String]) -> bool {
    let done = readable(lines);
    let is_reason = |fact: &Fact| fact::unsaid(fact, said, pattern).is_some_and(|unsaid| fact::is_same_deed(fact, said) || unsaid.iter().any(|word| fact::says(&done, word)));
    !is_told_where(said, lines) && facts.iter().any(is_reason)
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
        let first = |said: &str| recall(&book(), said, &[]).map(|(_, lines)| lines[0].clone());
        assert_eq!(first("app store'da Duolingo sayfasını aç").as_deref(), Some("find \"App Store\" \"Duolingo\""));
        assert_eq!(first("Lütfen App Store'da Google Haritalar sayfasını aç.").as_deref(), Some("find \"App Store\" \"Google Haritalar\""));
        assert_eq!(first("ekran kaç dakikada kilitleniyor?").as_deref(), Some("open \"Ayarlar\" at \"prefs:root=DISPLAY\""));
        // 'yi, 'u and 'ı are one ending
        assert_eq!(first("YouTube'u aç").as_deref(), Some("open \"YouTube\""));
        assert_eq!(first("Trendyol'u aç").as_deref(), Some("open \"Trendyol\""));
        // the pattern that knows more of the words is meant
        assert_eq!(recall(&book(), "Spotify'ı aç", &[]).map(|(_, lines)| lines.len()), Some(2));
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
        let lines = recall(&book(), "WhatsApp'tan Ali'ye geç kalacağım yaz", &[]).map(|(_, lines)| lines).unwrap_or_default();
        assert_eq!(lines, ["find \"WhatsApp\" \"Ali\"", "tap \"Ali\"", "type \"Mesaj\" \"geç kalacağım\"", "tap \"Gönder\""]);
        let lines = recall(&book(), "WhatsApp'tan Ayşe Teyze'ye \"tamam\" yaz", &[]).map(|(_, lines)| lines).unwrap_or_default();
        assert_eq!(lines[0], "find \"WhatsApp\" \"Ayşe Teyze\"");
        // endings inside a message belong to it, endings inside a name mean that it is none
        let lines = recall(&book(), "WhatsApp'tan Ali'ye Ayşe'yi aradım birazdan Ankara'dan çıkıyoruz yaz", &[]).map(|(_, lines)| lines).unwrap_or_default();
        assert_eq!(lines[2], "type \"Mesaj\" \"Ayşe'yi aradım birazdan Ankara'dan çıkıyoruz\"");
        assert_eq!(recall(&book(), "App Store'da Ali'nin önerdiği oyunun sayfasını aç", &[]), None);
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
        let line = |said: &str| recall(&book, said, &[]).map(|(_, lines)| lines[0].clone());
        assert_eq!(line("Haritalar'da Helsinki havalimanını göster").as_deref(), Some("find \"Harita\" \"Helsinki havalimanı\""));
        assert_eq!(line("Haritalar'da Kız Kulesi'ni göster").as_deref(), Some("find \"Harita\" \"Kız Kulesi\""));
        let link = [habit("Haritalar'da *'yi göster", &["open \"Harita\" at \"maps://?q=*1\""])];
        assert_eq!(recall(&link, "Haritalar'da Kız Kulesi'ni göster", &[]).map(|(_, lines)| lines[0].clone()).as_deref(), Some("open \"Harita\" at \"maps://?q=K%C4%B1z%20Kulesi\""));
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
            assert_eq!(recall(&book(), said, &[]), None, "{said}");
        }
    }

    #[test]
    fn what_the_owner_says_cannot_end_a_line_early() {
        let lines = recall(&[habit("* ara", &["find \"Safari\" \"*1\""])], "a\"b\\ ara", &[]).map(|(_, lines)| lines).unwrap_or_default();
        assert_eq!(lines, ["find \"Safari\" \"a\\\"b\\\\\""]);
    }

    #[test]
    fn somebody_is_looked_up_under_the_name_the_phone_has() {
        let names = [("annem", "Fatma Hanım"), ("Ahmet", "Ahmet Kaya")].map(|(said, means)| Name { said: said.into(), means: means.into() });
        let mut book = book();
        book.push(habit("Spotify'da *'yi çal", &["find \"Spotify\" \"*1\"", "tap \"Oynat\""]));
        book.push(habit("YouTube'da * ara", &["find \"YouTube\" \"*1\""]));
        book.push(habit("Telefon'dan *'yi ara", &["type \"Ara\" \"*1\"", "tap \"*1\"", "done \"*1 aranıyor.\""]));
        let lines = |said: &str| recall(&book, said, &names).map(|(_, lines)| lines).unwrap_or_default();
        let written = lines("WhatsApp'tan anneme annem gibi oldum yaz");
        assert_eq!(written, ["find \"WhatsApp\" \"Fatma Hanım\"", "tap \"Fatma Hanım\"", "type \"Mesaj\" \"annem gibi oldum\"", "tap \"Gönder\""]);
        assert_eq!(lines("WhatsApp'tan Ahmet'e geliyorum yaz")[1], "tap \"Ahmet Kaya\"");
        assert_eq!(lines("WhatsApp'tan Ahmet Usta'ya geliyorum yaz")[1], "tap \"Ahmet Usta\"");
        assert_eq!(lines("Telefon'dan annemi ara"), ["type \"Ara\" \"Fatma Hanım\"", "tap \"Fatma Hanım\"", "done \"Fatma Hanım aranıyor.\""]);
        // a song and something to search for are what they are called
        assert_eq!(lines("Spotify'da Annem'i çal")[0], "find \"Spotify\" \"Annem\"");
        assert_eq!(lines("YouTube'da annem ara")[0], "find \"YouTube\" \"annem\"");
    }

    #[test]
    fn habits_go_with_what_they_were_made_of() {
        let traces = |names: &[&str], things: &[&str]| Traces { names: names.iter().map(|name| (*name).to_owned()).collect(), things: things.iter().map(|thing| (*thing).to_owned()).collect() };
        let habits = [
            habit("WhatsApp'tan *'ye * yaz", &["find \"WhatsApp\" \"*1\""]),
            habit("WhatsApp'tan anneme * yaz", &["find \"WhatsApp\" \"Fatma Hanım\""]),
            habit("Eve yol tarifi ver", &["open \"Harita\" at \"maps://?daddr=Kempele%20Oulu\""]),
            habit("Müzik aç", &["open \"Spotify\"", "tap \"Oynat\""]),
            habit("Spotify'da * çal", &["find \"Spotify\" \"*1\""]),
        ];
        let left = |traces: &Traces| untouched(&habits, traces).into_iter().map(|habit| habit.pattern).collect::<Vec<_>>();
        assert_eq!(left(&traces(&["annem", "Fatma Hanım"], &[])), ["WhatsApp'tan *'ye * yaz", "Eve yol tarifi ver", "Müzik aç", "Spotify'da * çal"]);
        assert_eq!(left(&traces(&["ev", "Kempele"], &[])).len(), 4);
        // he names Spotify himself in the last one
        assert_eq!(left(&traces(&[], &["Spotify"])), ["WhatsApp'tan *'ye * yaz", "WhatsApp'tan anneme * yaz", "Eve yol tarifi ver", "Spotify'da * çal"]);
        assert_eq!(left(&Traces::default()).len(), habits.len());
    }

    fn facts(texts: &[(&str, Option<(&str, &str)>)]) -> Vec<Fact> {
        let new = |(text, name): &(&str, Option<(&str, &str)>)| fact::New { text: (*text).into(), slot: None, name: name.map(|(said, means)| Name { said: said.into(), means: means.into() }), quote: String::new(), source: fact::Source::Said, until: None, is_on_purpose: true };
        texts.iter().fold(fact::Memory::default(), |memory, known| fact::learned(&memory, &new(known), jiff::civil::Date::default())).facts
    }

    #[test]
    fn what_he_tells_overtakes_what_was_done_before() {
        let habits = [
            habit("müzik aç", &["open \"Müzik\"", "tap \"Oynat\""]),
            habit("Spotify'da * çal", &["find \"Spotify\" \"*1\""]),
            habit("App Store'da * sayfasını aç", &["find \"App Store\" \"*1\""]),
            habit("anneme * yaz", &["find \"WhatsApp\" \"Fatma Hanım\"", "type \"Mesaj\" \"*1\""]),
            habit("annemi ara", &["open \"Telefon\"", "tap \"Annem\""]),
            habit("bana kahve söyle", &["open \"Foodora\"", "tap \"Kahve\""]),
        ];
        let left = |text: &str, name: Option<(&str, &str)>| up_to_date(&habits, &facts(&[(text, name)])[0]).into_iter().map(|habit| habit.pattern).collect::<Vec<_>>();
        let all_but = |gone: &[&str]| habits.iter().map(|habit| habit.pattern.clone()).filter(|pattern| !gone.contains(&pattern.as_str())).collect::<Vec<_>>();
        assert_eq!(left("Müzik için Spotify kullanıyorsun.", None), all_but(&["müzik aç"]));
        assert_eq!(left("Kahveyi sütlü içiyorsun.", None), all_but(&["bana kahve söyle"]));
        // the one that knows her name already goes by it
        assert_eq!(left("Annem dediğin kişi Fatma Hanım.", Some(("annem", "Fatma Hanım"))), all_but(&["annemi ara"]));
        assert_eq!(left("Arabanı P3'e bıraktın.", None), all_but(&[]));
    }

    /// The same request, told and asked for.
    fn politely(said: &str) -> Vec<String> {
        let (before, order) = said.rsplit_once(' ').expect("more than one word");
        let asked = match order {
            "yaz" => ["yazar mısın", "yazabilir misin"],
            "ara" => ["arar mısın", "arayabilir misin"],
            _ => ["açar mısın", "açabilir misin"],
        };
        asked.iter().map(|order| format!("{before} {order}")).chain([said.to_owned()]).collect()
    }

    #[test]
    fn somebody_who_is_written_to_elsewhere_is_no_star() {
        let known = facts(&[
            ("Kardeşin Elif'e Instagram'dan yazılıyor.", None),
            ("Annem dediğin kişi rehberde Fatma Hanım; ona hep WhatsApp'tan yazılıyor.", Some(("annem", "Fatma Hanım"))),
            ("Patronun Mikko Laine, ona e-posta yazılıyor.", Some(("patronum", "Mikko Laine"))),
            ("Babanı her zaman görüntülü aramak istiyorsun.", None),
            ("Müzik için Spotify kullanıyorsun.", None),
        ]);
        let lines = |app: &str| [format!("find \"{app}\" \"*1\""), "tap \"*1\"".to_owned()];
        for (said, pattern, app, is_wrong) in [
            ("Elif'e yoldayım yaz", "*'ye * yaz", "WhatsApp", true),
            ("kardeşime yoldayım yaz", "*'ye * yaz", "WhatsApp", true),
            ("Elif'e yoldayım yaz", "Elif'e * yaz", "Instagram", false),
            ("WhatsApp'tan Elif'e yoldayım yaz", "WhatsApp'tan *'ye * yaz", "WhatsApp", false),
            ("Instagram'dan Elif'e yoldayım yaz", "Instagram'dan *'ye * yaz", "Instagram", false),
            ("Ali'ye yoldayım yaz", "*'ye * yaz", "WhatsApp", false),
            ("anneme yoldayım yaz", "*'ye * yaz", "WhatsApp", false),
            ("annemi ara", "*'yi ara", "Telefon", false),
            ("babamı ara", "*'yi ara", "Telefon", true),
            ("patronuma yoldayım yaz", "*'ye * yaz", "WhatsApp", true),
            ("App Store'da Spotify sayfasını aç", "App Store'da * sayfasını aç", "App Store", false),
        ] {
            for said in politely(said) {
                assert_eq!(is_wrong_for(&known, &said, pattern, &lines(app)), is_wrong, "{said}");
            }
        }
        for (said, pattern, app, is_for_her) in [
            ("Elif'e yoldayım yaz", "*'ye * yaz", "Instagram", true),
            ("Elif'e yoldayım yaz", "Elif'e * yaz", "Instagram", false),
            ("Instagram'dan Elif'e yoldayım yaz", "Instagram'dan *'ye * yaz", "Instagram", false),
            ("patronuma yoldayım yaz", "*'ye * yaz", "Mail", true),
            ("App Store'da Spotify sayfasını aç", "App Store'da * sayfasını aç", "App Store", false),
        ] {
            for said in politely(said) {
                assert_eq!(is_for_one(&known, &said, pattern, &lines(app)), is_for_her, "{said}");
            }
        }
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
