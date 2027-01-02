//! Habits: what was done once and worked runs again without a model, also with other names in it and in a politer form.
//!
//! A habit is what the owner says with a star for each part that changes, "App Store'da * sayfasını aç", and the lines
//! to carry out, where `*1` stands for what the first star was. Its steps pass the same rules as any other step.
//! Somebody the owner calls "annem" is looked up under the name the phone has for her. What he has told wins over a habit.

use std::borrow::Cow;
use std::collections::HashSet;

use jiff::civil::DateTime;
use serde::{Deserialize, Serialize};
use crate::language::Language;

use super::action::{self, Action};
use super::endings;
use super::english;
use super::fact::{self, Fact, Name, Traces};
use super::guard;
use super::lesson::{self, Nothing};
use super::links;
use super::words::fold;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Habit {
    pub pattern: String,
    pub lines: Vec<String>,
    /// How often in a row it did not work.
    pub failed: u32,
    pub last: DateTime,
    /// The pattern this is only another way of saying, for the same lines. Nil for what was learned from the owner's own words.
    #[serde(default)]
    pub of: Option<String>,
    /// Whether somebody has thought about how else he may say it.
    #[serde(default)]
    pub is_rephrased: bool,
    /// It ends where nobody saw whether a step worked, and not where somebody has to look. The next way that is clear takes its place.
    #[serde(default)]
    pub is_cut: bool,
    /// In which he said it. A phone that speaks the other one does not ask it, and the version before reads what is Turkish as it did.
    #[serde(default, skip_serializing_if = "is_turkish")]
    pub language: Language,
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde hands it over like this")]
fn is_turkish(language: &Language) -> bool {
    *language == Language::Turkish
}

fn is_english() -> bool {
    Language::now() == Language::English
}

impl Habit {
    pub fn new(pattern: &str, lines: Vec<String>, now: DateTime) -> Self {
        Self { pattern: pattern.to_owned(), lines, failed: 0, last: now, of: None, is_rephrased: false, is_cut: false, language: Language::now() }
    }
}

/// A habit that failed this often in a row is forgotten.
const MOST_FAILURES: u32 = 2;
/// Other ways of saying the same do not count.
pub(super) const MOST_HABITS: usize = 400;
/// A star that stands for more words than this has swallowed a second request.
const LONGEST_STAR: usize = 12;
const LONGEST_NAME: usize = 4;

/// A word without its case ending, which Turkish hangs on names with an apostrophe.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Word {
    /// As it was said, with its ending.
    whole: String,
    pub(super) said: String,
    pub(super) plain: String,
    pub(super) case: Option<Case>,
    /// He asks for it, "açar mısın", instead of telling somebody to do it.
    is_asked: bool,
    /// Says nothing about what is wanted, unless it stands in what is to be written.
    is_courtesy: bool,
}

/// The endings change with the sound of the word they hang on: 'yi in "Spotify'yi" is 'u in "YouTube'u".
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Case {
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
    let ends_in = |endings: &[&str]| {
        let plain = fold(&word.to_lowercase());
        endings.iter().find(|ending| plain.trim_end().ends_with(*ending)).map(|ending| ending.chars().count())
    };
    let cut = |count: usize| (letters.len() >= count + 2).then(|| letters[..letters.len() - count].iter().collect::<String>());
    // after a vowel stands a helping letter: eczane-y-i, or after a possessive istasyonu-n-u. "Can-a" and "Hasan-a" have none
    let (long, short): (&[&str], &[&str]) = match case {
        Case::Object => (&["yi", "yu", "ni", "nu"], &["i", "u"]),
        Case::To => (&["ye", "ya", "ne", "na"], &["e", "a"]),
        Case::At => (&["nde", "nda"], &["de", "da", "te", "ta"]),
        Case::From => (&["nden", "ndan"], &["den", "dan", "ten", "tan"]),
        _ => return None,
    };
    if let Some(count) = ends_in(long)
        && let [.., before, helping] = letters[..=letters.len() - count]
        && (if helping == 'n' || helping == 'N' { "ıiuüIİUÜ" } else { "aeıioöuüAEIİOÖUÜ" }).contains(before)
    {
        return cut(count);
    }
    cut(ends_in(short)?)
}

/// Say nothing about what is wanted.
const COURTESIES: [&str; 12] = ["lutfen", "hadi", "hemen", "simdi", "bana", "acaba", "freefall", "hey", "sey", "ee", "bi", "canim"];
/// Make a question of the word before them.
const ASKING: [&str; 4] = ["misin", "misiniz", "musun", "musunuz"];

/// The words of what was said. "Mısın" is a part of the word before it only at the end; elsewhere it is a name or stands in
/// what is dictated.
fn words(text: &str) -> Vec<Word> {
    let word = |piece: &str| {
        let said = piece.trim_matches(|c: char| ".,!?;:…\"“”()".contains(c));
        let (base, ending) = said.split_once(['\'', '’', '‘', '`']).map_or((said, None), |(base, ending)| (base, Some(ending)));
        // names are written with capitals inside, but are one word
        let plain = |text: &str| fold(&text.to_lowercase()).trim().to_owned();
        if is_english() {
            // an apostrophe ends no name here: "don't" is "dont"
            return (!said.is_empty()).then(|| Word { whole: said.to_owned(), said: said.to_owned(), plain: plain(&said.replace(['\'', '’', '‘', '`'], "")), case: None, is_asked: false, is_courtesy: false });
        }
        (!said.is_empty()).then(|| Word { whole: said.to_owned(), said: base.to_owned(), plain: plain(base), case: ending.map(|ending| case(&plain(ending))), is_asked: false, is_courtesy: COURTESIES.contains(&plain(base).as_str()) })
    };
    let words: Vec<Word> = text.split_whitespace().filter_map(word).collect();
    if is_english() {
        return english::without_courtesies(words);
    }
    let wanted: Vec<usize> = (0..words.len()).filter(|&at| !words[at].is_courtesy).collect();
    match wanted[..] {
        [.., order, asking] if words[asking].case.is_none() && ASKING.contains(&words[asking].plain.as_str()) => {
            let both = |word: &str| format!("{word} {}", words[asking].whole);
            let asked = Word { whole: both(&words[order].whole), said: both(&words[order].said), is_asked: true, ..words[order].clone() };
            words[..order].iter().cloned().chain([asked]).chain(words[asking + 1..].iter().cloned()).collect()
        }
        _ => words,
    }
}

/// The words of a pattern.
pub(super) fn wanted(pattern: &str) -> Vec<Word> {
    words(pattern).into_iter().filter(|word| !word.is_courtesy).collect()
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

/// The same for the word a request ends with, which casual speech lengthens: "aç" and "açsana".
fn is_same_order(a: &Word, b: &Word) -> bool {
    let is_coaxing = |a: &Word, b: &Word| endings::is_coaxing_for(&a.plain, &b.plain);
    is_same_word(a, b) || (a.case == b.case && (is_coaxing(a, b) || is_coaxing(b, a)))
}

/// Words that begin another request or take the first one back.
fn is_turn(word: &Word) -> bool {
    if is_english() {
        return english::is_turn(word);
    }
    ["ve", "sonra", "ama", "yok", "yo", "hayir", "degil", "pardon", "ardindan", "yani", "dur", "bosver", "vazgectim", "dogrusu", "yanlis", "haric"].contains(&word.plain.as_str())
}

/// What people have a phone do. There are more of these than anybody could list.
const ORDERS: [&str; 73] = [
    "ac", "al", "ara", "at", "azalt", "baglan", "bak", "bas", "baslat", "begen", "birak", "bosalt", "bul", "buyut", "cal", "calistir", "cek", "cevir", "cik", "cikar", "de", "dokun", "don", "duraklat", "durdur", "dusur", "duzelt", "ekle",
    "et", "gec", "gel", "gir", "git", "gonder", "goster", "hallet", "hatirlat", "ilet", "indir", "kal", "kaldir", "kapat", "katil", "kaydet", "kes", "kis", "kisalt", "koy", "kucult", "kullan", "kur", "ode", "oku", "ol", "olustur",
    "oynat", "paylas", "reddet", "sar", "sec", "sil", "sondur", "sor", "soyle", "tara", "tasi", "tut", "unut", "ver", "yap", "yavaslat", "yaz", "yukselt",
];

/// "Ekle", "oluştur" and "indir" are orders as well, and after "kapatıp", "bitince" and "izlerken" comes what is to be done then.
const ENDINGS: [&str; 13] = ["ken", "le", "la", "dir", "dur", "tir", "tur", "ip", "up", "inca", "ince", "unca", "unce"];

/// Whether a word gives this order, plainly, casually or politely. "Açar" does that only in a question.
pub(super) fn gives(word: &Word, order: &str) -> bool {
    word.plain == order || endings::is_coaxing_for(&word.plain, order) || (word.is_asked && endings::is_asking_for(&word.plain, order))
}

/// Whether a word may order something, or forbid it as "yazma" does. A few others are taken for orders, too, "arabayla".
pub(super) fn is_order(word: &Word) -> bool {
    if is_english() {
        return english::is_order(word);
    }
    let plain = word.plain.as_str();
    let stem = plain.strip_suffix("ma").or_else(|| plain.strip_suffix("me")).unwrap_or(plain);
    ORDERS.iter().any(|order| stem == *order || gives(word, order)) || ENDINGS.iter().any(|ending| stem.ends_with(ending)) || ASKING.contains(&plain) || word.is_asked
}

/// What a star stands for.
#[derive(Debug, Clone, PartialEq)]
struct Star {
    text: String,
    /// The same with every "lütfen" and "şimdi" that was said in it, for what is written as he dictates it.
    dictated: String,
    words: Vec<Word>,
    /// The pattern says what happens to it, as in "*'ye yaz". Without that it is a title, a text or something to search for.
    has_case: bool,
}

/// What people are called besides their names or instead of them.
const PEOPLE: [&str; 43] = [
    "abi", "abla", "agabey", "aile", "ailesi", "amca", "anne", "anneanne", "arkadas", "ask", "baba", "babaanne", "bebeg", "bey", "cocug", "dayi", "dede", "doktor", "eniste", "es", "gelin", "grubu", "hala", "hanim", "hoca", "kardes",
    "kari", "kiz", "koca", "kuzen", "mudur", "nine", "nisanli", "ogl", "oglu", "ogretmen", "patron", "sevgili", "teyze", "usta", "yegen", "yenge", "ekibi",
];

/// A word without the ending that the pattern wants, and whether that is certain: after an apostrophe, and of "anneme",
/// which has none because it is no proper name.
fn bare(word: &Word, case: &Case) -> Option<(String, bool)> {
    if word.case.as_ref() == Some(case) {
        return Some((word.said.clone(), true));
    }
    let bare = without(&word.said, case).filter(|_| word.case.is_none() && !word.is_courtesy)?;
    let is_mine = endings::of_mine(fold(&bare.to_lowercase()).trim(), &PEOPLE) == Some("");
    Some((bare, is_mine))
}

/// Whether a name goes on with this word: "Fatma teyzeye" does not go to Fatma alone.
fn is_part_of_a_name(word: &Word, case: &Case) -> bool {
    bare(word, case).is_some_and(|(bare, _)| {
        let plain = fold(&bare.to_lowercase());
        PEOPLE.contains(&plain.trim()) || endings::of_mine(plain.trim(), &PEOPLE) == Some("")
    })
}

/// How a star may end in `last`: what it says without the ending, and whether that is certain.
fn end(last: &Word, next: Option<&Word>, case: Option<&Case>) -> Option<(String, bool)> {
    let Some(case) = case else {
        // a text has all the words up to the next one of the pattern
        // in English nothing marks where a star ends, so of two ways to read a request neither is certain
        return (last.case.is_none() && next.is_none_or(|next| !next.is_courtesy)).then(|| (last.said.clone(), !is_english()));
    };
    bare(last, case).filter(|_| last.case.is_some() || !next.is_some_and(|next| is_part_of_a_name(next, case)))
}

/// What the stars of `pattern` stand for in `said`, if it is the same request. Where a name without an apostrophe could end
/// at two places, "Aliye hanıma teşekkürler" and "Ali", nobody knows whom he means.
fn matches(pattern: &[Word], said: &[Word]) -> Option<Vec<Star>> {
    let Some((first, rest)) = pattern.split_first() else { return said.iter().all(|word| word.is_courtesy).then(Vec::new) };
    if first.said != "*" {
        let (word, left) = said.iter().position(|word| !word.is_courtesy).and_then(|start| said[start..].split_first())?;
        let is_said = if rest.is_empty() { is_same_order(word, first) } else { is_same_word(word, first) };
        return if is_said { matches(rest, left) } else { None };
    }
    let mut ways = (1..=said.len().min(LONGEST_STAR)).filter_map(|length| {
        let (words, left) = said.split_at(length);
        let (last, before) = words.split_last()?;
        let (end, is_certain) = end(last, left.first(), first.case.as_ref())?;
        let stars = if words.iter().all(|word| word.is_courtesy) { None } else { matches(rest, left) }?;
        let end = (end.as_str(), last.is_courtesy);
        let said = |is_dictated: bool| before.iter().map(|word| (word.whole.as_str(), word.is_courtesy)).chain([end]).filter(|(_, is_courtesy)| is_dictated || !is_courtesy).map(|(word, _)| word).collect::<Vec<_>>().join(" ");
        Some((is_certain, [Star { text: said(false), dictated: said(true), words: words.to_vec(), has_case: first.case.is_some() }].into_iter().chain(stars).collect()))
    });
    let (is_certain, stars) = ways.next()?;
    (is_certain || ways.next().is_none()).then_some(stars)
}

/// Whether two patterns are for the same requests, however they are written.
pub(super) fn is_same(a: &str, b: &str) -> bool {
    are_same(&wanted(a), &wanted(b))
}

/// The same with the words of both patterns.
pub(super) fn are_same(a: &[Word], b: &[Word]) -> bool {
    let is_it = |(at, (one, other)): (usize, (&Word, &Word))| (one.said == "*") == (other.said == "*") && if at + 1 == a.len() { is_same_order(one, other) } else { is_same_word(one, other) };
    a.len() == b.len() && a.iter().zip(b).enumerate().all(is_it)
}

/// How much of a pattern is said word for word. Of two that fit, the one that knows more words is meant.
pub(super) fn weight(pattern: &[Word]) -> usize {
    pattern.iter().filter(|word| word.said != "*").count()
}

/// How many words of a pattern have to be said as they are.
pub fn literal_words(pattern: &str) -> usize {
    weight(&wanted(pattern))
}

fn has_turn(star: &Star) -> bool {
    star.words.iter().any(is_turn)
}

/// "Ali'nin önerdiği oyun" is a part of a sentence and nothing one could look up under that name.
fn is_one_thing(star: &Star) -> bool {
    if is_english() {
        return english::is_one_thing(&star.words);
    }
    let has_ending = |word: &Word| word.case.is_some() || endings::of_mine(&word.plain, &PEOPLE).is_some_and(|case| !case.is_empty());
    !has_turn(star) && star.words.split_last().is_some_and(|(_, before)| !before.iter().any(has_ending))
}

/// When something is to be done, if a name begins with it: "yarın Mehmet", "saat sekizde Ali".
const TIMES: [&str; 17] = ["yarin", "bugun", "aksam", "sabah", "ogle", "ogleden", "ogleyin", "gece", "birazdan", "hafta", "saat", "pazartesi", "sali", "carsamba", "persembe", "cuma", "cumartesi"];

/// Nobody is called "telefonu sessize al Mehmet" or "eve varınca annem". Of what is begun like that only the last part would
/// be done, and at once. A name may begin with what sounds like an order: "Kur Takip", "Al Jazeera".
fn is_more_than_a_name(star: &Star) -> bool {
    if is_english() {
        return english::is_more_than_a_name(&star.words);
    }
    let (first, others) = match &star.words[..] {
        [first, others @ ..] if !others.is_empty() => (first, others),
        _ => return false,
    };
    let is_time = TIMES.iter().any(|time| first.plain.strip_prefix(time).is_some_and(|ending| ["", "a", "e", "ya", "ye"].contains(&ending)));
    let is_until = |word: &Word| ["inca", "ince", "unca", "unce"].iter().any(|ending| word.plain.strip_suffix(ending).is_some_and(|stem| stem.len() > 1));
    is_time || is_until(first) || others.iter().any(|word| is_until(word) || ORDERS.iter().any(|order| gives(word, order)))
}

/// Stand for somebody or something that only he and Claude can tell: "beni ara", "bütün notları sil", "bir şey çal".
const POINTERS: [&str; 30] = [
    "ben", "beni", "seni", "onu", "bunu", "sunu", "bizi", "sizi", "kendimi", "onlari", "bunlari", "sunlari", "kim", "kimi", "bu", "su", "o", "son", "ilk", "ikinci", "ucuncu", "onceki", "sonraki", "once", "demin", "butun", "tum", "sey",
    "seyi", "seyler",
];

/// "İzlediğim", "açtığın" and "gittiğimiz": what somebody did something with before.
fn is_known_to_him(word: &Word) -> bool {
    let bare = ["imiz", "umuz", "iniz", "unuz", "im", "um", "in", "un", "i", "u"].iter().find_map(|whose| word.plain.strip_suffix(whose)).unwrap_or_default();
    ["dig", "dug", "tig", "tug"].iter().any(|ending| bare.strip_suffix(ending).is_some_and(|verb| verb.len() > 1))
}

/// Whether anything might be called like this, "Son Dakika" and "Al Jazeera" too.
fn could_be_a_title(star: &Star) -> bool {
    star.words.iter().filter(|word| !word.is_courtesy).count() <= LONGEST_NAME && is_one_thing(star)
}

fn is_name(star: &Star) -> bool {
    let is_pointing = || if is_english() { english::is_pointing(&star.words) } else { star.words.iter().any(|word| POINTERS.contains(&word.plain.as_str()) || is_known_to_him(word)) };
    could_be_a_title(star) && !is_more_than_a_name(star) && !is_pointing()
}

/// What points at something on the phone: "sekmeler arasında", "önceki aramamda", "geçen haftaki".
const POINTING: [&str; 8] = ["nda", "nde", "mda", "mde", "daki", "deki", "taki", "teki"];

/// "Evde ekmek nasıl yapılır kolay tarif" is no name, but can be searched for. "Bu sayfada geçen telefon numarası"
/// and "geçen gün izlediğim video" cannot.
fn is_search(star: &Star) -> bool {
    if is_english() {
        return is_name(star) || (is_one_thing(star) && !english::is_pointing(&star.words) && !star.words.iter().any(is_order));
    }
    let points = |word: &Word| POINTERS.contains(&word.plain.as_str()) || is_known_to_him(word) || ["burada", "buradan"].contains(&word.plain.as_str()) || POINTING.iter().any(|ending| word.plain.ends_with(ending));
    is_name(star) || (is_one_thing(star) && !star.words.iter().any(|word| is_order(word) || points(word)))
}

/// "Ali'ye geç kalacağımı yaz", "bir şey yaz" and "evin adresini yaz" say what to write about and are not the text itself. In English the word before
/// the star has to say that it is: "saying". "Tell Tom that I am late" and "write a poem about spring" are not.
fn is_described(star: &Star, before: Option<&Word>) -> bool {
    if is_english() {
        return !before.is_some_and(english::is_dictating) || english::is_more_than_the_text(&star.words);
    }
    let Some(last) = star.words.last() else { return false };
    let is_object = last.plain.len() > 5 && ["imi", "umu", "ini", "unu", "imizi", "umuzu", "inizi", "unuzu"].iter().any(|ending| last.plain.ends_with(ending));
    is_object || endings::is_asking_for(&last.plain, "yaz") || ["diye", "mesaj", "mesaji", "cevap", "sey", "seyler", "seyleri", "bunu", "sunu", "onu", "bunlari", "sunlari", "onlari"].contains(&last.plain.as_str())
}

/// With which something new is got, an app or a thing that is bought.
const GETTING: [&str; 3] = ["indir", "yukle", "al"];

/// Whether something new is got by this, by its order or because something is pressed for it in the App Store, whatever that is called:
/// "kur", "edin".
fn gets_something(pattern: &[Word], lines: &[String]) -> bool {
    let is_ordered = if is_english() {
        pattern.iter().any(|word| english::is_getting(word) || word.plain == "cart")
    } else {
        pattern.last().is_some_and(|last| GETTING.iter().any(|order| gives(last, order))) || pattern.iter().any(|word| ["siparis", "sepete"].contains(&word.plain.as_str()))
    };
    let is_installed = lines.iter().any(|line| line.starts_with("find \"App Store\"")) && lines.iter().any(|line| line.starts_with("tap ") && !line.contains('*'));
    is_ordered || is_installed
}

/// Whether he only describes what he wants to have. Where the pattern says "*'ye", that is not what he gets.
fn is_nameless(pattern: &[Word], lines: &[String], stars: &[Star]) -> bool {
    let is_object = |word: &Word| matches!(word.case, None | Some(Case::Object));
    let mut wished = pattern.iter().filter(|word| word.said == "*").zip(stars).enumerate();
    gets_something(pattern, lines) && wished.any(|(index, (word, star))| is_object(word) && is_wished_for(star) && !is_written(lines, index, star))
}

/// "Çocuğa bir yapboz oyunu" and "telefonuma Spotify" say more than what something is called. Whoever looks for these words gets the
/// first thing that has them.
fn is_wished_for(star: &Star) -> bool {
    if is_english() {
        return english::is_wished_for(&star.words);
    }
    let says_more = |word: &Word| ["bir", "bi", "icin", "ona", "bize", "onlara"].contains(&word.plain.as_str()) || endings::is_for(&word.plain, &PEOPLE) || endings::is_for(&word.plain, &["telefon", "tablet"]);
    star.words.split_last().is_some_and(|(_, before)| before.iter().any(says_more))
}

/// Whether what a star stands for is written as he says it, in a field or by a link. A name that is typed to look somebody up is not.
fn is_written(lines: &[String], index: usize, star: &Star) -> bool {
    let is_there = |line: &&String| line.starts_with("type ") && line.contains(&format!("*{}", index + 1));
    let is_search = |line: &String| fold(line.split('"').nth(1).unwrap_or_default()).split_whitespace().any(|word| ["ara", "arama", "bul", "search"].contains(&word));
    let is_linked = || lines.iter().filter(|line| line.starts_with("open ")).flat_map(|line| written(line)).any(|text| text.contains(&format!("*{}", index + 1)));
    !star.has_case && (lines.iter().filter(is_there).any(|line| !is_search(line)) || is_linked())
}

/// Whether each star is something that the lines can do that with: what is written may be any text of one sentence, what is
/// pressed or opened has to be a name. What is only searched for may be longer than one.
fn makes_sense(pattern: &[Word], lines: &[String], stars: &[Star]) -> bool {
    let only_searches = !lines.iter().any(|line| ["tap ", "hold ", "touch ", "set ", "type ", "enter"].iter().any(|deed| line.starts_with(deed)));
    stars.iter().enumerate().all(|(index, star)| {
        let others: Vec<&String> = lines.iter().filter(|line| line.contains(&format!("*{}", index + 1)) && !is_text(line)).collect();
        if others.is_empty() {
            let before = pattern.iter().enumerate().filter(|(_, word)| word.said == "*").nth(index).and_then(|(at, _)| pattern.get(at.checked_sub(1)?));
            let is_itself = !is_written(lines, index, star) || !is_described(star, before);
            is_itself && !has_turn(star)
        } else if only_searches && others.iter().all(|line| line.starts_with("find ")) {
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
    // "Safari'de ornek.fi adresini aç": what he said is the whole address, and not a word in one
    let is_address = link.starts_with(" at \"*");
    let written = |star: &Star| if is_address { links::address(&star.text) } else { links::encoded(&star.text) };
    let in_link = |text: String| stars.iter().enumerate().rev().fold(text, |text, (index, star)| text.replace(&format!("*{}", index + 1), &written(star)));
    let quoted = |star: &Star| star.text.replace('\\', "\\\\").replace('"', "\\\"");
    // from the last to the first, so that *1 is not found in *12
    let start = stars.iter().enumerate().rev().fold(start.to_owned(), |text, (index, star)| text.replace(&format!("*{}", index + 1), &quoted(star)));
    start + &in_link(link.to_owned())
}

/// Whoever wants something played means a song of that name and not his mother.
const WORKS: [&str; 6] = ["cal", "oynat", "izle", "dinle", "indir", "yukle"];

/// The stars as the phone calls them, where a line looks for them and does not only say or write them.
fn on_the_phone(pattern: &[Word], lines: &[String], stars: &[Star], names: &[Name]) -> Vec<Star> {
    let is_work = pattern.iter().any(|word| if is_english() { english::is_work(word) } else { WORKS.contains(&word.plain.as_str()) });
    // without endings only the word before a star tells that somebody is meant
    let is_somebody = |index: usize, star: &Star| {
        let before = pattern.iter().enumerate().filter(|(_, word)| word.said == "*").nth(index).and_then(|(at, _)| pattern.get(at.checked_sub(1)?));
        if is_english() { before.is_some_and(english::is_towards_somebody) } else { star.has_case }
    };
    let is_looked_up = |index: usize| lines.iter().any(|line| line.contains(&format!("*{}", index + 1)) && !is_text(line));
    let renamed = |(index, star): (usize, &Star)| match fact::meant(names, &star.text) {
        Some(means) if is_somebody(index, star) && !is_work && is_looked_up(index) => Star { text: means.to_owned(), ..star.clone() },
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
///
/// "Ali'ye güzel bir doğum günü mesajı yazar mısın" and "yazsana" ask for a text and do not dictate it, so nothing is written then
/// that nobody has thought about.
pub fn recall(habits: &[Habit], said: &str, names: &[Name]) -> Option<(String, Vec<String>)> {
    let language = Language::now();
    best(habits.iter().filter(|habit| habit.language == language).map(|habit| (habit, Cow::Owned(wanted(&habit.pattern)))), &words(said), names)
}

/// What somebody said, read once for all the habits it is compared with.
pub struct Said(Vec<Word>);

impl Said {
    pub fn new(said: &str) -> Self {
        Self(words(said))
    }
}

/// A habit that never changes, with its pattern read once: those that everybody has are asked for at every word he says.
pub struct Fixed {
    habit: Habit,
    pattern: Vec<Word>,
}

impl Fixed {
    pub fn new(habit: Habit) -> Self {
        // which words say nothing depends on the language
        let pattern = habit.language.within(|| wanted(&habit.pattern));
        Self { habit, pattern }
    }

    /// The same as `literal_words` of its pattern.
    pub fn weight(&self) -> usize {
        weight(&self.pattern)
    }
}

/// `recall` for habits that never change.
pub fn recall_fixed(habits: &[Fixed], said: &Said, names: &[Name]) -> Option<(String, Vec<String>)> {
    let language = Language::now();
    best(habits.iter().filter(|fixed| fixed.habit.language == language).map(|fixed| (&fixed.habit, Cow::Borrowed(&fixed.pattern[..]))), &said.0, names)
}

/// Of these habits, each with the words of its pattern, the one that is meant.
fn best<'a>(habits: impl Iterator<Item = (&'a Habit, Cow<'a, [Word]>)>, said: &[Word], names: &[Name]) -> Option<(String, Vec<String>)> {
    let order = said.iter().rfind(|word| !word.is_courtesy);
    let fits = habits.filter_map(|(habit, pattern)| {
        let stars: Vec<Star> = matches(&pattern, said)?.into_iter().enumerate().map(|(index, star)| if is_written(&habit.lines, index, &star) { Star { text: star.dictated.clone(), ..star } } else { star }).collect();
        let (last, order) = (pattern.last()?, order?);
        let is_asked = last.said != "*" && (order.is_asked || endings::is_coaxing_for(&order.plain, &last.plain));
        let is_composed = is_asked && stars.iter().enumerate().any(|(index, star)| is_written(&habit.lines, index, star));
        (!is_composed && !is_nameless(&pattern, &habit.lines, &stars) && makes_sense(&pattern, &habit.lines, &stars)).then(|| (weight(&pattern), habit, on_the_phone(&pattern, &habit.lines, &stars, names), stars))
    });
    // what he said himself once is more certain than what somebody thought he might say
    let (_, habit, known, stars) = fits.max_by_key(|(weight, habit, ..)| (*weight, habit.of.is_none(), habit.last))?;
    let lines: Vec<String> = habit.lines.iter().map(|line| fill(line, if is_dictated(line) { &stars } else { &known })).collect();
    let is_thought_up = |line: &String| written(line).iter().any(|text| is_made_up(text, said, names));
    match lines.iter().position(is_thought_up) {
        None => Some((habit.pattern.clone(), lines)),
        // the way there is known all the same, and only the text has to be thought of
        Some(at) if at > 0 => Some((habit.pattern.clone(), lines[..at].iter().cloned().chain(["look".to_owned()]).collect())),
        Some(_) => None,
    }
}

/// The same after somebody has just been answered, `before` being what he had said and what he heard.
pub fn recall_after(habits: &[Habit], said: &str, names: &[Name], before: Option<(&str, &str)>) -> Option<(String, Vec<String>)> {
    recall(habits, said, names).filter(|(_, lines)| !before.is_some_and(|before| leaves_out_a_name(lines, said, before)))
}

/// "İkincisini", "ötekini", "soldakini", "mavi olanı": one of several that were just named.
fn chooses(word: &Word) -> bool {
    let plain = word.plain.as_str();
    ["ikinci", "ucuncu", "ilkini", "oteki", "diger", "sonuncu"].iter().any(|start| plain.starts_with(start)) || ["dakini", "dekini", "takini", "tekini"].iter().any(|ending| plain.ends_with(ending)) || ["olani", "onu", "bunu", "sunu", "o"].contains(&plain)
}

/// "Yarın hava nasıl" after "Londra'da bugün hava nasıl": a question that names nothing may still be about what was named before, and the way
/// that is known for it leads to where he is himself. What he wants done stands for itself, and so does what names something. Where this is
/// wrong somebody thinks for a second.
fn leaves_out_a_name(way: &[String], said: &str, before: (&str, &str)) -> bool {
    let is_told = way.last().is_some_and(|line| line == "look" || line.starts_with("answer "));
    // an app is where, and not what
    let after_the_app = |line: &String| if line.starts_with("open ") { usize::MAX } else { usize::from(line.starts_with("find ")) };
    let is_named = way.iter().flat_map(|line| line.split('"').skip(1).step_by(2).skip(after_the_app(line))).map(fold).any(|name| !name.trim().is_empty() && fold(said).contains(&name));
    let said_words = words(said);
    // a Turkish request ends with its order, an English one begins with it
    let is_done = if is_english() {
        said_words.first().is_some_and(english::is_order)
    } else {
        said_words.iter().rfind(|word| !word.is_courtesy).is_some_and(|word| word.is_asked || ORDERS.iter().any(|order| gives(word, order)))
    };
    let asks_without_a_name = is_told && !is_named && !is_done && !names_something(said) && (names_something(before.0) || names_something(before.1));
    let is_chosen = || if is_english() { english::chooses(&said_words) } else { said_words.iter().any(chooses) };
    asks_without_a_name && !is_about_the_phone(way) || !is_named && is_chosen()
}

/// "Ekran kaç dakikada kilitleniyor": what is answered in the settings of iOS is about this phone, of which there is only one.
fn is_about_the_phone(way: &[String]) -> bool {
    matches!(way.first().map(|line| action::parse(line)), Some(Ok(Action::Open { app, .. })) if links::app_called(&app).is_some_and(|app| app.bundle_id == guard::SETTINGS))
}

/// By its capital, which dictation gives to the first word as well, or by the apostrophe that only names have.
fn names_something(said: &str) -> bool {
    // "I" and "I'm" have a capital in English and name nobody
    let is_oneself = |word: &str| is_english() && word.split(['\'', '’']).next() == Some("I");
    let is_name = |(at, word): (usize, &str)| word.starts_with(char::is_uppercase) && !is_oneself(word) && (at > 0 || (!is_english() && word.contains(['\'', '’'])));
    said.split_whitespace().enumerate().any(is_name)
}

/// What a line writes for somebody to read, in a field or by a link.
fn written(line: &str) -> Vec<String> {
    match action::parse(line) {
        Ok(Action::Type(_, text)) => vec![text],
        Ok(Action::Open { link: Some(link), .. }) => {
            let query = link.split_once(['?', '&']).map(|(_, query)| query.to_owned()).unwrap_or_default();
            url::form_urlencoded::parse(query.as_bytes()).filter(|(name, _)| ["text", "body", "message", "title"].contains(&name.as_ref())).map(|(_, text)| text.into_owned()).collect()
        }
        _ => Vec::new(),
    }
}

/// Whether somebody thought this text up, such as a good morning that is to be another one every day. Written from memory it would be
/// the same one again. "Anne, yoldayım" for "anneme yolda olduğumu yaz" is his own words in another form.
fn is_made_up(text: &str, said: &[Word], names: &[Name]) -> bool {
    // "I'm" is written with its apostrophe and compared as the two words that leaves
    let spoken = |word: &Word| if is_english() { fold(&word.whole.to_lowercase()).split_whitespace().map(str::to_owned).collect() } else { vec![word.plain.clone()] };
    let known: Vec<String> = said.iter().flat_map(spoken).chain(names.iter().flat_map(|name| fold(&name.means).split_whitespace().map(str::to_owned).collect::<Vec<_>>())).collect();
    let is_his = |word: &&str| known.iter().any(|other| other == word || word.chars().zip(other.chars()).take_while(|(a, b)| a == b).count() >= 4);
    let text = fold(text);
    let words: Vec<&str> = text.split_whitespace().collect();
    words.iter().filter(|word| is_his(word)).count() * 2 < words.len()
}

/// Whether somebody who speaks to the owner says this, as in "abine yaz". His names are known as he says them himself, so nobody would find out
/// here who "abi" is, and the phone may know another one.
pub(super) fn is_said_to_him(text: &str) -> bool {
    let words = words(text);
    if is_english() {
        return english::is_of_yours(&words);
    }
    words.iter().any(|word| endings::is_of_yours(&word.plain, &PEOPLE))
}

/// The app somebody wants open if he says nothing else: "Spotify'ı aç", "Spotify uygulamasını aç". Whether there is one of
/// that name has to be seen.
pub fn app_to_open(said: &str) -> Option<String> {
    let said = words(said);
    let patterns: &[&str] = if is_english() { &["open up *", "open *", "launch *", "get * open"] } else { &["* uygulamasını aç", "*'i aç", "* aç"] };
    patterns.iter().find_map(|pattern| matches(&wanted(pattern), &said)?.pop()).filter(could_be_a_title).map(|star| star.text)
}

/// The same where he says in English that it is an app, which nothing else can then be meant by: "open the Clock app".
pub fn app_called_app(said: &str) -> Option<String> {
    let said = words(said);
    ["open up * app", "open * app", "launch * app", "get * app open"].iter().find_map(|pattern| matches(&wanted(pattern), &said)?.pop()).filter(could_be_a_title).map(|star| star.text)
}

/// All that was said, without what is polite around it, as it may be nothing but the name of an app.
pub fn bare_name(said: &str) -> String {
    words(said).iter().map(|word| word.said.as_str()).collect::<Vec<_>>().join(" ")
}

/// Whether the owner says that the last thing was not what he meant.
pub fn is_correction(said: &str) -> bool {
    let said = fold(said);
    let (wrong, no) = match Language::now() {
        Language::Turkish => ([" yanlis ", " oyle degil ", " o degil ", " bu degil ", " onu demedim "], " hayir "),
        Language::English => ([" wrong ", " not that ", " not this ", " not like that ", " didn t say that "], " no "),
    };
    wrong.iter().any(|words| said.contains(words)) || said.starts_with(no)
}

/// Without other ways of saying what is not known any more.
pub(super) fn whole(habits: Vec<Habit>) -> Vec<Habit> {
    let origins: HashSet<&str> = habits.iter().filter(|habit| habit.of.is_none()).map(|habit| habit.pattern.as_str()).collect();
    let has_origin = |habit: &Habit| habit.of.as_ref().is_none_or(|of| origins.contains(of.as_str()));
    habits.iter().filter(|habit| has_origin(habit)).cloned().collect()
}

/// The habits with a new one, which takes the place of an older one for the same request.
pub fn learned(habits: &[Habit], pattern: &str, lines: Vec<String>, now: DateTime) -> Vec<Habit> {
    with(habits, Habit::new(pattern, lines, now))
}

/// The same for one that ends where nobody saw whether a step worked.
pub fn learned_so_far(habits: &[Habit], pattern: &str, lines: Vec<String>, now: DateTime) -> Vec<Habit> {
    with(habits, Habit { is_cut: true, ..Habit::new(pattern, lines, now) })
}

fn with(habits: &[Habit], new: Habit) -> Vec<Habit> {
    let is_overtaken = |habit: &Habit| habit.language == new.language && (is_same(&habit.pattern, &new.pattern) || habit.of.as_ref().is_some_and(|of| is_same(of, &new.pattern)));
    let (mut own, others): (Vec<Habit>, Vec<Habit>) = habits.iter().filter(|habit| !is_overtaken(habit)).cloned().partition(|habit| habit.of.is_none());
    own.sort_by_key(|habit| std::cmp::Reverse(habit.last));
    own.truncate(MOST_HABITS - 1);
    own.push(new);
    whole(own.into_iter().chain(others).collect())
}

/// The lines that such a habit would lead to for what somebody says.
pub fn tried(pattern: &str, lines: &[String], said: &str, names: &[Name]) -> Option<Vec<String>> {
    recall(&[Habit::new(pattern, lines.to_vec(), DateTime::default())], said, names).map(|(_, lines)| lines)
}

/// Whether lines that were found for what he said this time can take the place of those of a habit that did not work, for everything that it is
/// for: they do the same under its pattern, speak of everybody of whom the old ones spoke, and lead as far.
fn heals(broken: &Habit, said: &str, names: &[Name], pattern: &str, lines: &[String]) -> bool {
    let found = tried(pattern, lines, said, names);
    found.is_some() && found == tried(&broken.pattern, lines, said, names) && (1..=3).all(|star| !speaks_of(&broken.lines, star) || speaks_of(lines, star)) && (lesson::ends_open(&broken.lines) || !lesson::ends_open(lines))
}

/// Whether every step of a habit that did not work was taken in the end all the same: only something else came in between, such as a sheet that shows
/// once. Whoever learned that with it would look for the sheet the next time. If it comes again, the habit is forgotten and learned anew with it.
pub fn was_only_held_up(broken: &Habit, said: &str, names: &[Name], way: &[String]) -> bool {
    let Some(known) = tried(&broken.pattern, &broken.lines, said, names).filter(|_| !broken.is_cut) else { return false };
    let mut taken = way.iter().map(|line| action::parse(line));
    let is_step = |line: &&String| !["done", "answer", "expect ", "look"].iter().any(|word| line.starts_with(word));
    known.iter().filter(is_step).map(|line| action::parse(line)).all(|step| step.is_ok() && taken.any(|taken| taken.ok() == step.clone().ok()))
}

/// Under which pattern something new is learned. What was found because a habit did not work takes its place at once. If it does less, that may
/// be because of the name he said this time, so the old one gets another chance; the second time it is gone, and there is none to take care of.
pub fn place(broken: Option<&Habit>, said: &str, names: &[Name], pattern: &str, lines: &[String]) -> Result<String, Nothing> {
    match broken {
        Some(broken) if heals(broken, said, names, pattern, lines) => Ok(broken.of.clone().unwrap_or_else(|| broken.pattern.clone())),
        Some(broken) if is_same(&broken.pattern, pattern) || broken.of.as_ref().is_some_and(|of| is_same(of, pattern)) => Err(Nothing::Worse),
        _ => Ok(pattern.to_owned()),
    }
}

/// Say only that something is to be seen.
const SHOWING: [&str; 19] = [
    "ac", "goster", "git", "gir", "bul", "getir", "gec", "sayfa", "sayfayi", "sayfasi", "sayfasini", "sayfasina", "ekrani", "ekranini", "ekranina", "kismini", "bolumunu", "bolumune", "yeri",
];

/// Whether these lines do something with what this star stands for, and do not only say it.
fn speaks_of(lines: &[String], star: usize) -> bool {
    lines.iter().any(|line| line.contains(&format!("*{star}")) && !["done ", "expect "].iter().any(|word| line.starts_with(word)))
}

/// Whether a pattern would do for other requests what was only right for this one: "* sayfasını aç" is not only for the settings, and whoever
/// says another name wants something else than the same. Where somebody looks in the end he sees that.
pub fn is_too_wide(pattern: &str, lines: &[String]) -> bool {
    let words = wanted(pattern);
    let stars = words.iter().filter(|word| word.said == "*").count();
    if !lesson::ends_open(lines) && (1..=stars).any(|star| !speaks_of(lines, star)) {
        return true;
    }
    let is_showing = |word: &Word| if is_english() { english::is_showing(word) } else { SHOWING.contains(&word.plain.as_str()) };
    let is_anything = words.iter().any(|word| word.said == "*") && words.iter().all(|word| word.said == "*" || is_showing(word));
    is_anything && lines.iter().any(|line| matches!(action::parse(line), Ok(Action::Open { app, .. } | Action::Find { app, .. }) if !app.contains('*')))
}

/// The habits with other ways to say what one of them does. Nothing that is known already changes its meaning.
pub fn rephrased(habits: &[Habit], pattern: &str, others: &[String]) -> Vec<Habit> {
    let Some(origin) = habits.iter().find(|habit| habit.of.is_none() && habit.pattern == pattern) else { return habits.to_vec() };
    let origin = Habit { is_rephrased: true, ..origin.clone() };
    // every pattern is read once: a full book has thousands of them, and the service waits for this
    let mut unknown: Vec<(&String, Vec<Word>)> = others.iter().map(|other| (other, wanted(other))).collect();
    for habit in habits {
        if unknown.is_empty() {
            break;
        }
        let known = wanted(&habit.pattern);
        unknown.retain(|(_, words)| !are_same(&known, words));
    }
    let new = unknown.into_iter().map(|(other, _)| Habit { pattern: other.clone(), of: Some(pattern.to_owned()), ..origin.clone() });
    habits.iter().map(|habit| if habit.pattern == pattern { origin.clone() } else { habit.clone() }).chain(new).collect()
}

/// What the owner said himself when this was learned.
pub fn origin<'a>(habits: &'a [Habit], pattern: &'a str) -> &'a str {
    habits.iter().find(|habit| habit.pattern == pattern).and_then(|habit| habit.of.as_deref()).unwrap_or(pattern)
}

/// The habits after one of them was used.
pub fn used(habits: &[Habit], pattern: &str, has_worked: bool, now: DateTime) -> Vec<Habit> {
    let origin = origin(habits, pattern);
    let after = |habit: &Habit| match habit.pattern == pattern {
        true if has_worked => Habit { failed: 0, last: now, ..habit.clone() },
        true => Habit { failed: habit.failed + 1, ..habit.clone() },
        // what is asked for in other words is still needed
        false if has_worked && habit.pattern == origin => Habit { last: now, ..habit.clone() },
        false => habit.clone(),
    };
    whole(habits.iter().map(after).filter(|habit| habit.failed < MOST_FAILURES).collect())
}

pub fn forgotten(habits: &[Habit], pattern: &str) -> Vec<Habit> {
    whole(habits.iter().filter(|habit| habit.pattern != pattern).cloned().collect())
}

/// The habits that know nothing of what is gone. One that goes to Spotify for "müzik aç" has that from a fact; one for
/// "Spotify'da * çal" has it from the owner's own words.
pub fn untouched(habits: &[Habit], traces: &Traces) -> Vec<Habit> {
    let does = |habit: &Habit, word: &str| habit.lines.iter().any(|line| fact::says(&links::readable(line), word));
    let knows = |habit: &Habit| {
        traces.names.iter().any(|name| fact::says(&habit.pattern, name) || does(habit, name))
            || traces.things.iter().any(|thing| !fact::says(&habit.pattern, thing) && does(habit, thing))
    };
    whole(habits.iter().filter(|habit| !knows(habit)).cloned().collect())
}

/// All that these lines do, as people write it.
pub(super) fn readable(lines: &[String]) -> String {
    lines.iter().map(|line| links::readable(line)).collect::<Vec<_>>().join(" ")
}

/// The habits without those that something new has overtaken. "Müzik aç" opened Apple's app until he said that it is
/// Spotify.
pub fn up_to_date(habits: &[Habit], new: &Fact) -> Vec<Habit> {
    let is_overtaken = |habit: &Habit| fact::is_about(new, &endings::words(&habit.pattern)) && !fact::is_heeded(new, &habit.pattern, &readable(&habit.lines));
    whole(habits.iter().filter(|habit| !is_overtaken(habit)).cloned().collect())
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
        Habit::new(pattern, lines.iter().map(|line| (*line).to_owned()).collect(), DateTime::default())
    }

    #[test]
    fn a_text_that_somebody_thought_up_is_not_written_again() {
        let daily = "WhatsApp'tan Zeynep'e her gün farklı güzel bir günaydın mesajı yaz ve gönder";
        let made_up = [habit(daily, &["find \"WhatsApp\" \"Zeynep\"", "tap \"Zeynep\"", "type \"Mesaj\" \"Kahven sıcak, yolun açık olsun\"", "tap \"Gönder\""])];
        // it goes at once to the place where somebody has to think
        assert_eq!(recall(&made_up, daily, &[]).map(|(_, lines)| lines).unwrap_or_default(), ["find \"WhatsApp\" \"Zeynep\"", "tap \"Zeynep\"", "look"]);
        let by_link = [habit("Selin'e tatlı bir şey yaz", &["open \"WhatsApp\" at \"whatsapp://send?phone=1&text=Kahven%20s%C4%B1cak%20olsun\""])];
        assert_eq!(recall(&by_link, "Selin'e tatlı bir şey yaz", &[]), None);
        let until = [habit(daily, &["find \"WhatsApp\" \"Zeynep\"", "tap \"Zeynep\"", "look"])];
        assert!(recall(&until, daily, &[]).is_some());
        let his_own = [habit("anneme yolda olduğumu yaz", &["type \"Mesaj\" \"Anne, yoldayım.\"", "tap \"Gönder\""])];
        assert!(recall(&his_own, "anneme yolda olduğumu yaz", &[]).is_some());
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
        for (said, app) in [("Spotify'ı aç", Some("Spotify")), ("Google Haritalar uygulamasını aç", Some("Google Haritalar")), ("WhatsApp aç lütfen", Some("WhatsApp")), ("Ayarları aç", Some("Ayarlar")), ("Kamerayı aç", Some("Kamera")), ("Son Dakika'yı aç", Some("Son Dakika")), ("Al Jazeera'yı açar mısın", Some("Al Jazeera")), ("Spotify'ı aç ve çal", None), ("Alarmı kapat", None), ("App Store'da Duolingo sayfasını aç", None)] {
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
        let page = [habit("Safari'de * adresini aç", &["open \"Safari\" at \"*1\""])];
        for (said, line) in [("Safari'de https://ornek.fi/kitap?no=79991 adresini aç", "open \"Safari\" at \"https://ornek.fi/kitap?no=79991\""), ("Safari'de ornek.fi adresini aç", "open \"Safari\" at \"https://ornek.fi\"")] {
            assert_eq!(recall(&page, said, &[]).map(|(_, lines)| lines[0].clone()).as_deref(), Some(line), "a whole address stays as it is");
        }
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
        let new = |(text, name): &(&str, Option<(&str, &str)>)| fact::New { text: (*text).into(), slot: None, name: name.map(|(said, means)| Name { said: said.into(), means: means.into() }), quote: String::new(), source: fact::Source::Said, until: None, is_on_purpose: true, asked: Vec::new() };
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

    /// The same request, told, asked for and said casually.
    fn politely(said: &str) -> Vec<String> {
        let (before, order) = said.rsplit_once(' ').expect("more than one word");
        let asked = match order {
            "yaz" => ["yazar mısın", "yazabilir misin", "yazsana", "yazıver"],
            "ara" => ["arar mısın", "arayabilir misin", "arasana", "arayıver"],
            _ => ["açar mısın", "açabilir misin", "açsana", "açıver"],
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
    fn a_way_that_was_found_anew_takes_the_place_of_the_one_that_broke() {
        let play = habit("Spotify'da * çal", &["find \"Spotify\" \"*1\"", "tap \"Oynat\"", "done \"*1 çalıyor.\""]);
        let other = Habit { of: Some(play.pattern.clone()), ..habit("Spotify'dan * oynat", &["find \"Spotify\" \"*1\"", "tap \"Oynat\"", "done \"*1 çalıyor.\""]) };
        let at = |broken: &Habit, said: &str, pattern: &str, lines: &[&str]| place(Some(broken), said, &[], pattern, &habit(pattern, lines).lines);
        let anew = ["find \"Spotify\" \"*1\"", "tap \"Karışık Çal\"", "done \"*1 çalıyor.\""];
        assert_eq!(at(&play, "Spotify'da Sezen Aksu çal", "Spotify'da * çal", &anew).as_deref(), Ok("Spotify'da * çal"));
        // whatever he said this time and whatever the teacher made of it
        assert_eq!(at(&other, "Spotify'dan Sezen Aksu oynat", "Spotify'dan * oynat", &anew).as_deref(), Ok("Spotify'da * çal"));
        // it may be only this name that is not there, and for the others the old way is better
        assert_eq!(at(&play, "Spotify'da Sezen Aksu çal", "Spotify'da * çal", &["find \"Spotify\" \"*1\"", "look"]), Err(Nothing::Worse));
        assert_eq!(at(&play, "Spotify'da Sezen Aksu çal", "Spotify'da Sezen Aksu çal", &["find \"Spotify\" \"Sezen Aksu\"", "tap \"Karışık Çal\""]).as_deref(), Ok("Spotify'da Sezen Aksu çal"));
        let open = habit("Spotify'da * çal", &["find \"Spotify\" \"*1\"", "look"]);
        assert!(at(&open, "Spotify'da Sezen Aksu çal", "Spotify'da * çal", &anew).is_ok());
    }

    #[test]
    fn a_sheet_that_shows_once_changes_no_habit() {
        let play = habit("Spotify'da * çal", &["find \"Spotify\" \"*1\"", "tap \"*1\"", "tap \"Oynat\"", "done \"*1 çalıyor.\""]);
        let held_up = |habit: &Habit, way: &[&str]| was_only_held_up(habit, "Spotify'da Sezen Aksu çal", &[], &way.iter().map(|line| (*line).to_owned()).collect::<Vec<_>>());
        let (find, tap) = ("find \"Spotify\" \"Sezen Aksu\"", "tap \"Sezen Aksu\" (chosen after looking at the page)");
        assert!(held_up(&play, &[find, "tap \"Şimdi değil\"", "look", tap, "tap \"Oynat\"", "done \"Çalıyor.\""]));
        // called otherwise, left out, or in another order
        for way in [&[find, tap, "tap \"Karışık Çal\""][..], &[find, "tap \"Oynat\""], &[find, "tap \"Oynat\"", tap], &[]] {
            assert!(!held_up(&play, way), "{way:?}");
        }
        // of a way that is known only so far there is more to learn
        assert!(!held_up(&Habit { is_cut: true, ..play }, &[find, tap, "tap \"Oynat\""]));
    }

    #[test]
    fn nothing_that_shows_just_anything_is_learned_for_one_app() {
        let is_wide = |pattern: &str, lines: &[&str]| is_too_wide(pattern, &habit(pattern, lines).lines);
        assert!(is_wide("* sayfasını aç", &["open \"Ayarlar\"", "tap \"*1\""]) && is_wide("*'yi göster", &["find \"Harita\" \"*1\""]));
        assert!(!is_wide("Ayarlar'da * sayfasını aç", &["open \"Ayarlar\"", "tap \"*1\""]) && !is_wide("*'ye * yaz", &["find \"WhatsApp\" \"*1\"", "type \"Mesaj\" \"*2\""]));
        let one = ["open \"Hava Durumu\"", "answer value of \"Yarın\""];
        assert!(is_wide("*'nin yarınki hava tahmini", &one) && !is_wide("*'nin yarınki hava tahmini", &[one[0], "look"]));
        assert!(!is_wide("Pil sayfasını aç", &["open \"Ayarlar\"", "tap \"Pil\""]) && !is_wide("*'yi aç", &["open \"*1\""]));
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

    /// `rephrased` as it was when it read both patterns of every pair anew. What takes its place has to say the same.
    fn rephrased_pair_by_pair(habits: &[Habit], pattern: &str, others: &[String]) -> Vec<Habit> {
        let Some(origin) = habits.iter().find(|habit| habit.of.is_none() && habit.pattern == pattern) else { return habits.to_vec() };
        let origin = Habit { is_rephrased: true, ..origin.clone() };
        let new = others.iter().filter(|other| !habits.iter().any(|habit| is_same(&habit.pattern, other))).map(|other| Habit { pattern: other.clone(), of: Some(pattern.to_owned()), ..origin.clone() });
        habits.iter().map(|habit| if habit.pattern == pattern { origin.clone() } else { habit.clone() }).chain(new).collect()
    }

    /// The same for `whole`, when it went through all habits for each of them.
    fn whole_pair_by_pair(habits: &[Habit]) -> Vec<Habit> {
        let has_origin = |habit: &Habit| habit.of.as_ref().is_none_or(|of| habits.iter().any(|other| other.of.is_none() && other.pattern == *of));
        habits.iter().filter(|habit| has_origin(habit)).cloned().collect()
    }

    fn other_way(pattern: &str, of: &str) -> Habit {
        Habit { of: Some(of.to_owned()), ..habit(pattern, &["look"]) }
    }

    fn texts(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|text| (*text).to_owned()).collect()
    }

    /// As many habits as there may be, `ways` patterns for each of them.
    fn full_book(origins: usize, ways: usize) -> Vec<Habit> {
        let origin = |at: usize| format!("Uygulama{at}'da * sayfasını aç");
        let others = |at: usize| (1..ways).map(move |way| other_way(&format!("Uygulama{at}'dan * bölümünü {way} göster"), &origin(at)));
        (0..origins).flat_map(|at| [habit(&origin(at), &["find \"App Store\" \"*1\"", "tap \"*1\""])].into_iter().chain(others(at))).collect()
    }

    #[test]
    fn only_what_is_not_known_yet_is_another_way_to_say_it() {
        let book = [habit("Spotify'da * çal", &["look"]), habit("İstanbul'u göster", &["look"]), other_way("Isparta'yı göster", "İstanbul'u göster")];
        let added = |others: &[&str]| rephrased(&book, "Spotify'da * çal", &texts(others)).split_off(book.len()).into_iter().map(|habit| habit.pattern).collect::<Vec<_>>();
        for known in ["Spotify'da * çal", "spotify’da   * ÇAL!", "\tSpotifyda * çal.", "Lütfen Spotify'da * çalsana", "Spotify'da * çalar mısın?", "istanbul'u göster", "İSTANBUL'U GÖSTER", "ısparta'yı göster"] {
            assert!(added(&[known]).is_empty(), "{known}");
        }
        for new in ["Spotify'dan * çal", "Spotify'da Tarkan çal", "Spotify'da * * çal", "* çal", "*", "Ankara'yı göster"] {
            assert_eq!(added(&[new]), [new]);
        }
        // in the order in which they were thought of, and what stands there twice was never looked for here
        assert_eq!(added(&["* oynat", "Spotify'da * çal", "* çal", "* oynat"]), ["* oynat", "* çal", "* oynat"]);
        assert!(added(&[]).is_empty());
        // nothing but politeness is no word at all, and neither is an empty text
        assert_eq!(added(&["", " \t", "...", "lütfen"]).len(), 4);
        // nobody has to think about it again, also if nothing was found
        assert!(rephrased(&book, "Spotify'da * çal", &[])[0].is_rephrased);
        for unknown in ["Müzik aç", "Isparta'yı göster"] {
            assert_eq!(rephrased(&book, unknown, &texts(&["* oynat"])), book);
        }
        assert_eq!(rephrased(&[], "Müzik aç", &texts(&["* oynat"])), []);
    }

    #[test]
    fn reading_every_pattern_once_changes_nothing() {
        const PIECES: [&str; 28] = [
            "*", "*'ye", "*'yi", "* ", "App Store'da", "app store’DA", "Appstoreda", "İstanbul'u", "istanbulu", "ISTANBUL'U", "Isparta", "ısparta", "ığdır'dan", "aç", "AÇ!", "açsana", "açar mısın", "mısın", "lütfen", "şimdi", "", "...", "\t", "“çal”", "çal,", "please", "don't",
            "dont",
        ];
        // always the same numbers, so that whatever fails fails again
        let mut seed: u64 = 27;
        let mut below = |end: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            usize::try_from(seed >> 33).expect("31 bits") % end
        };
        let mut added = 0;
        for language in [Language::Turkish, Language::English] {
            for _ in 0..400 {
                let mut pattern = || (0..below(4)).map(|_| PIECES[below(PIECES.len())]).collect::<Vec<_>>().join(" ");
                let patterns: Vec<String> = (0..14).map(|_| pattern()).collect();
                let others: Vec<String> = (0..10).map(|_| pattern()).collect();
                let book: Vec<Habit> = patterns.iter().enumerate().map(|(at, pattern)| if at % 3 == 2 { other_way(pattern, &patterns[below(patterns.len())]) } else { habit(pattern, &["look"]) }).collect();
                language.within(|| {
                    let more = rephrased(&book, &patterns[0], &others);
                    assert_eq!(more, rephrased_pair_by_pair(&book, &patterns[0], &others), "{patterns:?} {others:?}");
                    assert_eq!(whole(more.clone()), whole_pair_by_pair(&more));
                    added += more.len() - book.len();
                });
            }
        }
        assert!((1..8000).contains(&added), "some were known and some were not: {added}");
    }

    #[test]
    fn another_way_goes_with_what_it_belongs_to() {
        let kept = |habits: &[Habit]| whole(habits.to_vec()).into_iter().map(|habit| habit.pattern).collect::<Vec<_>>();
        assert!(kept(&[]).is_empty());
        // it may stand before it, and there may be two of the same
        assert_eq!(kept(&[other_way("b", "a"), habit("a", &[]), habit("a", &[]), other_way("b", "a")]), ["b", "a", "a", "b"]);
        // only to the letter, and never to another way
        assert!(kept(&[other_way("b", "a"), other_way("c", "b")]).is_empty());
        assert_eq!(kept(&[habit("Müzik aç", &[]), other_way("b", "müzik aç"), other_way("c", "Müzik aç "), other_way("d", "Müzik aç")]), ["Müzik aç", "d"]);
    }

    #[test]
    fn a_full_book_learns_and_forgets_as_a_small_one_does() {
        let now = DateTime::default();
        let book = full_book(MOST_HABITS, 33);
        assert_eq!(book.len(), 13_200);
        let last = book[13_200 - 33].pattern.clone();
        // every second one is known already, the first ones at the far end of the book
        let others: Vec<String> = (0..32).map(|at| if at % 2 == 0 { book[13_199 - at].pattern.to_uppercase().replace("BÖLÜMÜNÜ", "bölümünü") } else { format!("* sayfasına {at} git") }).collect();
        let more = rephrased(&book, &last, &others);
        let new: Vec<&str> = more[book.len()..].iter().map(|habit| habit.pattern.as_str()).collect();
        assert_eq!(new, others.iter().skip(1).step_by(2).map(String::as_str).collect::<Vec<_>>());
        assert!(more[book.len()..].iter().all(|habit| habit.of.as_ref() == Some(&last) && habit.is_rephrased));
        assert_eq!(more.iter().zip(&book).filter(|(after, before)| after != before).count(), 1);
        // it goes after the second failure, with all 32 and 16 other ways of saying it, and nothing else does
        let left = used(&used(&more, &last, false, now), &last, false, now);
        assert_eq!(left, book[..13_200 - 33]);
    }
}
