//! What a press confirms. "Onayla" says nothing about it, the page does: a sum of money, a day, both or neither. Which sum will be taken nobody can
//! read out of a page for certain, so nothing is picked out: the lines that speak of money or a day go to the owner as they stand, and they are what
//! his yes is for.

use super::guard::words;
use super::screen::{Item, Role, Screen};
use crate::ax::ObjectRef;

/// The lines of the page that a confirming press is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stakes {
    /// Without it they speak of a day or a time only.
    pub is_money: bool,
    pub lines: Vec<String>,
}

impl Stakes {
    pub fn text(&self) -> String {
        self.lines.join(" · ")
    }

    /// Whether nothing but clocks has changed since. `later` and `newer` are two looks a moment apart: what is another one in both of them runs by
    /// itself. A sum is no clock, and no more lines may have changed than clocks run.
    pub fn still_hold(&self, later: Option<&Self>, newer: Option<&Self>) -> bool {
        let (Some(later), Some(newer)) = (later, newer) else { return false };
        let gone = |from: &Self, to: &Self| from.lines.iter().filter(|line| !to.lines.contains(line)).cloned().collect::<Vec<_>>();
        let clocks: Vec<String> = gone(later, newer).iter().map(|line| shape(line)).collect();
        let is_clocks = |lines: Vec<String>| lines.len() <= clocks.len() && lines.iter().all(|line| !names_money(line) && clocks.contains(&shape(line)));
        self.is_money == newer.is_money && is_clocks(gone(self, newer)) && is_clocks(gone(newer, self))
    }
}

/// So many lines he can take in at once. How many more there are he is told.
const MOST: usize = 4;
/// Of a longer line only what stands around the money and the days.
const LONGEST: usize = 120;

/// Whole words, folded. A label that merely mentions one, as "Onaylanan takaslar" does, confirms nothing.
const VERBS: [&str; 22] = [
    "onayla", "onayliyorum", "onaylayin", "onaylayip", "tamamla", "tamamlayin", "olustur", "olusturun", "cagir", "cagirin", "baslat", "baslatin", "confirm", "accept", "agree", "approve", "authorize", "authorise", "vahvista", "vahvistan", "hyväksy", "hyväksyn",
];
const PHRASES: [&str; 4] = ["onay ver", "onay verin", "kabul et", "kabul ediyorum"];
/// Beside a verb they say nothing about what is confirmed.
const FILLERS: [&str; 31] = [
    "kabul", "onay", "ver", "verin", "et", "ediyorum", "edip", "ve", "all", "tumunu", "hepsini", "tum", "zorunlu", "gerekli", "secimi", "secimini", "modunu", "modu", "turunu", "mode", "necessary", "only", "vain", "kaikki", "välttämättomät", "kapat", "devam", "close", "continue", "valinta", "the",
];
/// Choices, not commitments, when a label names nothing else beside the verb. "Dil kursunu onayla" does.
const CHOICES: [&str; 16] = ["dil", "dili", "dilini", "language", "languages", "kieli", "kielen", "harita", "haritayi", "map", "maps", "filtre", "filtreyi", "filtreleri", "filter", "filters"];
const COOKIES: [&str; 3] = ["cerez", "cookie", "eväste"];
/// "Tümünü kabul et" says of nothing in particular that it takes all of it.
const ALL: [&str; 10] = ["all", "tumunu", "hepsini", "tum", "kaikki", "zorunlu", "gerekli", "necessary", "välttämättomät", "only"];
/// On the line of what is to be paid.
const TOTALS: [&str; 9] = ["toplam", "tutar", "odenecek", "total", "amount", "yhteensä", "maksettava", "genel", "kesinti"];
/// On the line of a clock that runs down, which is no day of anything.
const RUNS_OUT: [&str; 7] = ["kaldi", "kalan", "suren", "suresi", "remaining", "left", "jäljellä"];

/// The name by which an item is known, in full: some have it in their value.
pub fn name_of(item: &Item) -> &str {
    if item.full_label().trim().is_empty() { item.full_value() } else { item.full_label() }
}

/// Whether a control of this name confirms something.
pub fn confirms(name: &str) -> bool {
    let name = words(name);
    let parts: Vec<&str> = name.split_whitespace().collect();
    parts == ["onay"] || parts.iter().any(|word| VERBS.contains(word)) || PHRASES.iter().any(|phrase| name.contains(&format!(" {phrase} ")))
}

/// What the page gives a control of this name to confirm. `pressed` is the one that is meant, where several have the same name.
pub fn of(name: &str, pressed: Option<ObjectRef>, screen: &Screen) -> Option<Stakes> {
    if confirms(name) && !is_choice(name, screen) { around(name, pressed, screen) } else { None }
}

/// The same, whatever the control is called: "Öde" says itself what it does, but not how much.
pub fn around(name: &str, pressed: Option<ObjectRef>, screen: &Screen) -> Option<Stakes> {
    // a tab or a heading of this name only goes somewhere; what is pressed is not it
    let folded = words(name);
    let named: Vec<usize> = (0..screen.items.len()).filter(|at| words(name_of(&screen.items[*at])) == folded).collect();
    if !named.is_empty() && named.iter().all(|at| matches!(screen.items[*at].role, Role::Tab | Role::Title)) {
        return None;
    }
    let lines = lines(name, screen);
    let is_money = lines.iter().any(|line| line.is_money);
    if !is_money && !lines.iter().any(|line| line.is_day) {
        return None;
    }
    // of several rows with the same button the pressed one's own line comes first
    let at = named.iter().copied().find(|at| pressed == Some(screen.items[*at].object)).filter(|_| named.len() > 1);
    let near = |line: &Line| named.iter().map(|named| named.abs_diff(line.at)).min().unwrap_or(0);
    let mut chosen: Vec<&Line> = lines.iter().collect();
    chosen.sort_by_key(|line| (line.rank, near(line), line.at));
    chosen.truncate(MOST);
    // a line before a button belongs to it sooner than one behind it
    chosen.sort_by_key(|line| match at {
        Some(at) => (2 * at.abs_diff(line.at) + usize::from(line.at > at), line.at),
        None => (0, line.at),
    });
    let mut told: Vec<String> = chosen.iter().map(|line| shortened(&line.text)).collect();
    if lines.len() > MOST {
        told.push(format!("… +{}", lines.len() - MOST));
    }
    Some(Stakes { is_money, lines: told })
}

fn is_choice(name: &str, screen: &Screen) -> bool {
    let name = words(name);
    let rest: Vec<&str> = name.split_whitespace().filter(|word| !VERBS.contains(word) && !FILLERS.contains(word)).collect();
    let speaks_of_cookies = |text: &str| words(text).split_whitespace().any(|word| COOKIES.iter().any(|cookie| word.starts_with(cookie)));
    if rest.is_empty() {
        return name.split_whitespace().any(|word| ALL.contains(&word)) && screen.items.iter().any(|item| speaks_of_cookies(&item.text()));
    }
    rest.iter().all(|word| CHOICES.contains(word) || COOKIES.iter().any(|cookie| word.starts_with(cookie)))
}

struct Line {
    at: usize,
    text: String,
    is_money: bool,
    is_day: bool,
    /// Who comes first if there are too many: what is chosen, the line of the total, other texts, what can still be chosen.
    rank: u8,
}

/// What on the page speaks of money or a day, in its order, and with it what is chosen there. A field that cannot be changed says as much as any other.
fn lines(name: &str, screen: &Screen) -> Vec<Line> {
    let read: Vec<(usize, &Item, String)> = screen.items.iter().enumerate().filter(|(_, item)| item.role != Role::Tab || item.is_selected).map(|(at, item)| (at, item, text_of(item))).filter(|(.., text)| !text.is_empty()).collect();
    let text = |at: Option<usize>| at.and_then(|at| read.get(at)).map_or("", |(.., text)| text.as_str());
    // a sum can stand in several pieces: "1.250" and "TL", "₺" and "1.250", "1.250" and ",99 TL"
    let is_piece = |at: usize| {
        let (before, here, after) = (text(at.checked_sub(1)), text(Some(at)), text(Some(at + 1)));
        is_number(here) && [before, after].iter().any(|next| is_currency(next) || names_money(next)) || is_currency(here) && [before, after].iter().any(|next| is_number(next))
    };
    let is_chosen = |item: &Item| item.is_selected || item.role == Role::Wheel;
    let shown = plain(name);
    let mut lines: Vec<Line> = Vec::new();
    let telling: Vec<(usize, bool, bool)> = (0..read.len()).map(|at| (at, names_money(text(Some(at))) || is_piece(at), names_a_day(text(Some(at))) && !runs_out(text(Some(at))))).collect();
    if !telling.iter().any(|(_, is_money, is_day)| *is_money || *is_day) {
        return lines;
    }
    let chosen: Vec<String> = read.iter().filter(|(_, item, _)| is_chosen(item)).map(|(.., text)| shape(text)).collect();
    for ((index, is_money, is_day), (at, item, text)) in telling.into_iter().zip(&read) {
        let is_context = is_chosen(item) && text.chars().count() <= 40;
        // of times to choose from only the chosen one is meant
        let is_passed_over = !is_chosen(item) && !item.role.is_passive() && chosen.contains(&shape(text));
        let is_itself = *text == shown && shown.chars().count() <= LONGEST && !(is_money || is_day);
        if !(is_money || is_day || is_context) || is_passed_over || is_itself || lines.iter().any(|line| line.text == *text && !is_piece(index)) {
            continue;
        }
        let is_total = words(text).split_whitespace().any(|word| TOTALS.iter().any(|total| word.starts_with(total)));
        let rank = match () {
            () if is_chosen(item) => 0,
            () if is_total => 1,
            () if item.role.is_passive() || item.role.takes_text() => 2,
            () => 3,
        };
        lines.push(Line { at: *at, text: text.clone(), is_money, is_day, rank });
    }
    lines
}

/// Its name and its value, told apart, or "Kalkış 11:00" and "450 TL" would be one number.
fn text_of(item: &Item) -> String {
    let (label, value) = (plain(item.full_label()), plain(item.full_value()));
    match (label.is_empty(), value.is_empty() || value == label) {
        (true, _) => value,
        (false, true) => label,
        (false, false) => format!("{}: {value}", label.trim_end_matches(':')),
    }
}

/// With every kind of space as a plain one, and without the marks that only steer the direction of writing: iOS writes "4,99\u{a0}€".
fn plain(text: &str) -> String {
    let is_mark = |c: &char| matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    let text: String = text.chars().filter(|c| !is_mark(c)).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How a text is built, whatever its numbers and words are: "10:00" like "11:00", "Cmt 16" like "Paz 17".
fn shape(text: &str) -> String {
    let mut shape = String::new();
    for c in text.chars().map(|c| if c.is_numeric() { '0' } else if c.is_alphabetic() { 'a' } else { c }) {
        if !(shape.ends_with(c) && c.is_alphanumeric()) {
            shape.push(c);
        }
    }
    shape
}

/// Of a long text what stands around each sum and each day in it, the first ones and the last.
fn shortened(text: &str) -> String {
    const AROUND: usize = 4;
    const PIECES: usize = 2;
    if text.chars().count() <= LONGEST {
        return text.to_owned();
    }
    let tokens: Vec<&str> = text.split(' ').collect();
    let mut pieces: Vec<(usize, usize)> = Vec::new();
    // a number and its month or its currency are two
    for at in (0..tokens.len()).filter(|at| [1, 2].iter().any(|length| tokens.get(*at..at + length).is_some_and(|some| names_money(&some.join(" ")) || names_a_day(&some.join(" "))))) {
        let (from, to) = (at.saturating_sub(AROUND), (at + AROUND + 1).min(tokens.len()));
        match pieces.last_mut() {
            Some(last) if from <= last.1 => last.1 = to,
            _ => pieces.push((from, to)),
        }
    }
    if pieces.len() > 2 * PIECES {
        pieces.drain(PIECES..pieces.len() - PIECES);
    }
    let told: Vec<String> = pieces.iter().map(|(from, to)| tokens[*from..*to].join(" ").chars().take(2 * LONGEST).collect()).collect();
    // what is only chosen has none of them
    if told.is_empty() { text.chars().take(LONGEST).collect::<String>() + "…" } else { format!("…{}…", told.join(" … ")) }
}

fn runs_out(text: &str) -> bool {
    !names_money(text) && words(text).split_whitespace().any(|word| RUNS_OUT.contains(&word))
}

/// Every sign of a currency that there is.
pub(super) fn is_sign(c: char) -> bool {
    matches!(c, '$' | '¢'..='¥' | '\u{20a0}'..='\u{20cf}')
}

/// Runs of letters, of digits, and signs of a currency by themselves. What was hidden as a code may have been a sum.
fn runs(text: &str) -> Vec<String> {
    let kind = |c: char| if is_sign(c) { 3 } else if c.is_ascii_digit() || c == '•' { 2 } else if c.is_alphabetic() { 1 } else { 0 };
    let mut runs: Vec<(u8, String)> = Vec::new();
    let mut last = 0;
    for c in text.chars() {
        let now = kind(c);
        match runs.last_mut() {
            Some((_, run)) if now == last && now != 0 => run.push(c),
            _ if now != 0 => runs.push((now, c.to_string())),
            _ => {}
        }
        last = now;
    }
    runs.into_iter().map(|(_, run)| run).collect()
}

pub(super) fn names_a_currency(run: &str) -> bool {
    const CODES: [&str; 28] = [
        "tl", "eur", "usd", "gbp", "kr", "sek", "nok", "dkk", "chf", "pln", "zł", "czk", "huf", "ron", "bgn", "jpy", "cny", "inr", "rub", "uah", "azn", "gel", "aed", "sar", "cad", "aud", "cent", "cents",
    ];
    const NAMES: [&str; 9] = ["lira", "euro", "avro", "dolar", "dollar", "sterlin", "pound", "kurus", "sentti"];
    let name = words(&run.to_lowercase());
    let name = name.trim();
    // "try" is an English word, too
    run.starts_with(is_sign) || run == "TRY" || CODES.contains(&name) || NAMES.iter().any(|known| name.starts_with(known))
}

fn names_money(text: &str) -> bool {
    let runs = runs(text);
    runs.iter().any(|run| run.starts_with(|c: char| c.is_ascii_digit() || c == '•')) && runs.iter().any(|run| names_a_currency(run))
}

/// Nothing but the name of a currency.
fn is_currency(text: &str) -> bool {
    matches!(&runs(text)[..], [only] if names_a_currency(only))
}

/// Nothing but a number.
fn is_number(text: &str) -> bool {
    text.contains(|c: char| c.is_ascii_digit()) && text.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ' ' | '-' | '+'))
}

/// Whether a text names a day or a time, in Turkish, English or Finnish. Noise is the judge's to absorb; a duration or a message time can stand here,
/// too, and that costs a question.
fn names_a_day(text: &str) -> bool {
    /// With their endings: "cumartesiye", "yarınki", "lauantaina".
    const DAYS: [&str; 26] = [
        "pazartesi", "sali", "carsamba", "persembe", "cuma", "pazar", "yarin", "bugun", "haftaya", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "today", "tomorrow", "tonight", "maanantai", "tiistai", "keskiviik", "torstai",
        "perjantai", "lauantai", "sunnuntai",
    ];
    const FINNISH: [&str; 2] = ["tänään", "huomenna"];
    /// Words of their own elsewhere, so a number has to stand beside them.
    const SHORT_DAYS: [&str; 17] = ["pzt", "sal", "car", "per", "cum", "cmt", "paz", "mon", "tue", "wed", "thu", "fri", "sat", "sun", "la", "su", "pe"];
    const MONTHS: [&str; 57] = [
        "ocak", "subat", "mart", "nisan", "mayis", "haziran", "temmuz", "agustos", "eylul", "ekim", "kasim", "aralik", "oca", "sub", "mar", "nis", "haz", "tem", "agu", "eyl", "eki", "kas", "ara",
        "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december", "jan", "feb", "apr", "jun", "jul", "aug", "sep", "sept", "oct", "nov", "dec",
        "tammi", "helmi", "maalis", "huhti", "touko", "kesä", "heinä", "elo", "syys", "loka", "marras",
    ];
    const HOURS: [&str; 3] = ["saat", "klo", "at"];
    let line = plain(text);
    let edges = [',', ';', ':', '(', ')', '[', ']', '"', '|', '·', '•', '!', '?'];
    // "11:00'de" and "16 Ocak'ta" have their endings behind an apostrophe
    let tokens: Vec<&str> = line.split(' ').filter_map(|token| token.trim_matches(edges).split(['\'', '’']).next()).filter(|token| !token.is_empty()).collect();
    let folded: Vec<String> = tokens.iter().map(|token| words(&token.to_lowercase()).trim().trim_end_matches('.').to_owned()).collect();
    let number = |token: &str, most: u32| !token.is_empty() && token.len() <= 2 && token.chars().all(|c| c.is_ascii_digit()) && token.parse::<u32>().is_ok_and(|number| number <= most);
    let is_year = |token: &str| token.len() == 4 && (token.starts_with("19") || token.starts_with("20")) && token.chars().all(|c| c.is_ascii_digit());
    // "11:00", "14.30", "11:00PM", "3pm", "11:00-13:00"
    let is_time = |token: &str| {
        let moment = |token: &str| {
            let digits = token.trim_end_matches(|c: char| c.is_alphabetic());
            let half = token[digits.len()..].to_lowercase();
            digits.split_once([':', '.']).is_some_and(|(hour, minute)| minute.len() == 2 && number(hour, 23) && number(minute, 59)) || ["am", "pm"].contains(&half.as_str()) && number(digits, 12)
        };
        token.split(['-', '–']).all(moment)
    };
    // "16.01.2027", "2027-01-16", "16/1", "16.1."
    let is_date = |token: &str| {
        let parts: Vec<&str> = token.trim_end_matches('.').split(['.', '/', '-']).collect();
        match parts[..] {
            [day, month, year] => number(day, 31) && number(month, 31) && (is_year(year) || number(year, 99)) || is_year(day) && number(month, 12) && number(year, 31),
            [day, month] => number(day, 31) && number(month, 31) && (token.ends_with('.') || token.contains('/') || month.len() == 2 && !token.contains('-')),
            _ => false,
        }
    };
    let is_day_of_month = |at: Option<usize>| {
        at.and_then(|at| tokens.get(at)).is_some_and(|token| {
            let token = token.trim_end_matches('.');
            number(token, 31) || token.split(['-', '–']).all(|day| number(day, 31)) || ["th", "st", "nd", "rd"].iter().any(|ending| token.strip_suffix(ending).is_some_and(|day| number(day, 31)))
        })
    };
    let is_month = |at: usize| MONTHS.iter().any(|month| folded[at] == *month || folded[at].strip_prefix(month).is_some_and(|rest| rest.starts_with("kuu")));
    let is_beside_a_number = |at: usize| is_day_of_month(at.checked_sub(1)) || is_day_of_month(Some(at + 1));
    (0..tokens.len()).any(|at| {
        let word = folded[at].as_str();
        let next = tokens.get(at + 1).copied().unwrap_or_default();
        is_time(tokens[at]) || is_date(tokens[at]) || DAYS.iter().any(|day| word.starts_with(day)) || FINNISH.contains(&word)
            // "11 AM", "saat 11", "klo 11–13"
            || number(tokens[at], 12) && folded.get(at + 1).is_some_and(|half| ["am", "pm", "a.m", "p.m"].contains(&half.as_str()))
            || HOURS.contains(&word) && next.split(['-', '–']).all(|hour| number(hour, 24))
            // "16 Ocak", "Jan 16", "16. tammikuuta", "Ocak 2027", "Cmt 16"
            || is_month(at) && (is_beside_a_number(at) || is_year(next))
            || SHORT_DAYS.contains(&word) && is_beside_a_number(at)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ax::traits::{DISABLED, SELECTED, TAB};
    use crate::core::screen::tests::page;

    const TEXT: i64 = 48;
    const BUTTON: i64 = 9;
    const FIELD: i64 = 49;

    type Row<'a> = (i64, u64, &'a str, &'a str);

    fn on(name: &str, rows: &[Row<'_>]) -> Option<Stakes> {
        of(name, None, &page(rows))
    }

    /// What the card says with these texts over a button "Onayla".
    fn card(texts: &[&str]) -> String {
        let rows: Vec<Row<'_>> = texts.iter().map(|text| (TEXT, 0, *text, "")).chain([(BUTTON, 1, "Onayla", "")]).collect();
        on("Onayla", &rows).map(|stakes| stakes.text()).unwrap_or_default()
    }

    fn is_money(text: &str) -> bool {
        on("Onayla", &[(TEXT, 0, text, "")]).is_some_and(|stakes| stakes.is_money)
    }

    #[test]
    fn money_is_seen_however_it_is_written() {
        for text in [
            "$1,000", "€4,99", "1.297,40 TL", "1 297,40 TL", "340TL", "Toplam 4,99\u{a0}€", "\u{200e}₺340", "250 Türk Lirası", "250 LİRA", "250 lirası", "Tutar (TL) 1.250,00", "TRY1.250,00", "EUR25.00", "250,-TL", "25,- €", "1,5 milyon TL", "25 bin TL", "₺100–200", "250 kr", "¥1,200", "25 euro",
            "25 eurolla", "99 dolar", "99 kuruş", "250 AED", "İndirim kodu uygulandı, toplam •••• TL",
        ] {
            assert!(is_money(text), "{text}");
            assert_eq!(card(&[text]), plain(text), "as it stands on the page");
        }
        for text in ["5 ürün", "Ücretsiz", "TL", "Lira", "1.250", "Try 2 more", "%20 indirim", "3 taksit"] {
            assert!(!is_money(text), "{text}");
        }
        // longer than what is shown of an item, and cut to what matters
        let long = format!("{} Toplam 1.250 TL", "Sepetindeki ürünler ve teslimat seçeneğin aşağıda. ".repeat(5));
        assert!(card(&[&long]).ends_with("Toplam 1.250 TL…") && card(&[&long]).chars().count() < 120, "{}", card(&[&long]));
    }

    #[test]
    fn a_sum_in_pieces_is_one_and_a_number_beside_it_is_none_of_it() {
        assert_eq!(card(&["Toplam", "1.250,00", "TL"]), "1.250,00 · TL");
        assert_eq!(card(&["₺", "1.250"]), "₺ · 1.250");
        assert_eq!(card(&["1.250", ",99 TL"]), "1.250 · ,99 TL");
        let value = |label: &str, value: &str| on("Onayla", &[(TEXT, 0, label, value)]).map(|stakes| stakes.text());
        assert_eq!(value("Tutar (TL)", "1.250,00").as_deref(), Some("Tutar (TL): 1.250,00"));
        assert_eq!(value("Kalkış 11:00", "450 TL").as_deref(), Some("Kalkış 11:00: 450 TL"));
        assert_eq!(value("Yetişkin 2", "450 TL").as_deref(), Some("Yetişkin 2: 450 TL"));
    }

    /// Which sum will be taken nobody can say for certain, so he sees all of them, and another one is another card.
    #[test]
    fn no_line_hides_another() {
        for texts in [
            &["Toplam bakiye 12.000 TL", "Tutar 5.000 TL"][..], &["Toplam indirim 50 TL", "Toplam", "950 TL"], &["Total savings $50", "Amount due $950"], &["Tutar 5.000 TL", "Vergi kesintisi 20 TL"], &["Ara toplam 900 TL", "Kargo 50 TL", "Genel tutar 950 TL"],
            &["16 Ocak Cumartesi 11:00", "Toplam 500 TL"],
        ] {
            for text in texts.iter().filter(|text| **text != "Toplam") {
                assert!(card(texts).contains(text), "{texts:?}: {}", card(texts));
            }
        }
        let basket = |sum: &str| on("Alışverişi tamamla", &[(TEXT, 0, sum, ""), (BUTTON, 1 | SELECTED, "Hızlı teslimat 29,90 TL", ""), (BUTTON, 1, "Standart teslimat 0 TL", "")]).map(|stakes| stakes.text());
        assert_eq!(basket("Sepet tutarı 1.250 TL").as_deref(), Some("Sepet tutarı 1.250 TL · Hızlı teslimat 29,90 TL · Standart teslimat 0 TL"));
        assert!(on("50 TL indirimle onayla", &[(TEXT, 0, "Toplam 9.950 TL", "")]).is_some_and(|stakes| stakes.text() == "Toplam 9.950 TL"));
        // the total comes along however many there are, and he hears that there are more
        let many: Vec<String> = (1..9).map(|number| format!("Ürün {number}00 TL")).collect();
        let texts: Vec<&str> = many.iter().map(String::as_str).chain(["Toplam 3.600 TL"]).collect();
        assert!(card(&texts).ends_with("Toplam 3.600 TL · … +5"), "{}", card(&texts));
    }

    #[test]
    fn of_rows_with_the_same_button_the_pressed_one_is_told_first() {
        let screen = page(&[(TEXT, 0, "Elektrik 400 TL", ""), (BUTTON, 1, "Onayla", ""), (TEXT, 0, "Su 300 TL", ""), (BUTTON, 1, "Onayla", "")]);
        let card = |at: usize| of("Onayla", Some(screen.items[at].object), &screen).map(|stakes| stakes.text());
        assert_eq!((card(1).as_deref(), card(3).as_deref()), (Some("Elektrik 400 TL · Su 300 TL"), Some("Su 300 TL · Elektrik 400 TL")));
    }

    #[test]
    fn what_cannot_be_changed_or_is_a_chosen_tab_counts_as_well() {
        assert_eq!(on("Onayla", &[(FIELD, DISABLED, "Tutar", "1.250 TL")]).map(|stakes| stakes.text()).as_deref(), Some("Tutar: 1.250 TL"));
        assert_eq!(on("Taksi çağır", &[(BUTTON, TAB | SELECTED, "Sarı 340 TL", ""), (BUTTON, TAB, "Siyah 520 TL", "")]).map(|stakes| stakes.text()).as_deref(), Some("Sarı 340 TL"));
        let card = "Elektrik faturası, Kuzey Enerji Dağıtım Anonim Şirketi, Ocak dönemi, müşteri Deniz Örnek, 1.250 TL, Onayla";
        assert!(on(card, &[(BUTTON, 1, card, "")]).is_some_and(|stakes| stakes.is_money && stakes.text().contains("1.250 TL")));
        let screen = page(&[(TEXT, 0, "Toplam 1.250 TL", ""), (BUTTON, 1, "", "Onayla")]);
        assert_eq!(name_of(&screen.items[1]), "Onayla");
    }

    #[test]
    fn a_day_is_seen_however_it_is_written() {
        for text in [
            "16 Ocak Cumartesi 11:00", "Cumartesi, 16 Ocak 2027, saat 14.30", "Teslimat 16.01.2027 11:00 - 13:00", "Cmt 16 Oca 11:00", "Saturday January 16 at 11:00 AM", "Sat, Jan 16th", "11 AM", "11:00PM", "3pm", "la 16.1. klo 11.00", "lauantai 16. tammikuuta", "Yarın akşam", "16/01",
            "16 Ocak'ta saat 11:00'de", "11:00’de", "Cumartesi'ye", "yarına", "klo 11", "Saat 11", "2027-01-16", "16-01-2027", "Cmt 16", "lauantaina", "Tomorrow’s visit", "16-17 Ocak", "Ocak 2027", "CUMARTESİ",
        ] {
            assert_eq!(card(&[text]), text);
        }
        for text in ["Masa 4", "4 kişi", "Mart ayının menüsü", "Ara", "May I help?", "Sürüm 27.3", "3 dakika", "Sat", "12 ay taksit", "Rezervasyon süren 04:59", "Kalan 04:59"] {
            assert_eq!(card(&[text]), "", "{text}");
        }
        let old_and_new = format!("Şu anki randevun 12 Ocak Salı 10:00 için kayıtlı. {} Yeni randevun 17 Ocak Pazar 21:00 olacak.", "Bu randevuyu değiştirdiğinde eski saat başkasına verilir ve geri alınamaz.".repeat(2));
        assert!(["12 Ocak Salı 10:00", "17 Ocak Pazar 21:00"].iter().all(|day| card(&[&old_and_new]).contains(day)), "{}", card(&[&old_and_new]));
    }

    /// What is chosen says which day it is, however little stands on it, and what is not chosen would only mislead.
    #[test]
    fn the_chosen_day_and_hour_stand_on_the_card() {
        let chosen = |rows: &[Row<'_>]| on("Randevuyu onayla", rows).map(|stakes| stakes.text()).unwrap_or_default();
        let on = BUTTON;
        assert_eq!(chosen(&[(on, 1 | SELECTED, "Cmt 16", ""), (on, 1, "Paz 17", ""), (on, 1 | SELECTED, "11:00", ""), (on, 1, "12:00", "")]), "Cmt 16 · 11:00");
        assert_eq!(chosen(&[(TEXT, 0, "Ocak 2027", ""), (on, 1 | SELECTED, "16", ""), (on, 1, "17", ""), (on, 1 | SELECTED, "11:00", "")]), "Ocak 2027 · 16 · 11:00");
        assert_eq!(chosen(&[(on, TAB, "Bugün", ""), (on, TAB | SELECTED, "Yarın", ""), (on, 1 | SELECTED, "14:00-16:00", "")]), "Yarın · 14:00-16:00");
        assert_eq!(chosen(&[(on, 1 | SELECTED, "16 Ocak Cumartesi", ""), (on, 1, "Saat", "14:00")]), "16 Ocak Cumartesi · Saat: 14:00");
        assert_eq!(chosen(&[(39, 0, "", "Cmt 16 Oca"), (39, 0, "", "11"), (39, 0, "", "30")]), "Cmt 16 Oca · 11 · 30");
        let slots = ["09:00", "10:00", "11:00", "12:00", "13:00", "18:00"].map(|time| (on, 1, time, ""));
        assert!(chosen(&[&slots[..], &[(TEXT, 0, "Seçtiğin saat: 16 Ocak 18:00", "")]].concat()).contains("16 Ocak 18:00"));
        // a label that says half of it does not hide the other half
        assert_eq!(on_label("11:00 randevusunu onayla", "17 Ocak Pazar"), "17 Ocak Pazar");
        assert_eq!(on_label("Cumartesi randevusunu onayla", "Saat 21:00"), "Saat 21:00");
    }

    fn on_label(name: &str, text: &str) -> String {
        on(name, &[(TEXT, 0, text, "")]).map(|stakes| stakes.text()).unwrap_or_default()
    }

    #[test]
    fn choices_and_cookies_confirm_nothing_that_is_his() {
        let shop: [Row<'_>; 2] = [(TEXT, 0, "Kahve makinesi 4.250 TL", ""), (TEXT, 0, "Çerezleri (cookies, evästeet) kullanıyoruz", "")];
        for name in [
            "Tümünü kabul et", "Tüm çerezleri kabul et", "Çerezleri kabul et", "Zorunlu çerezleri kabul et", "Tümünü kabul et ve devam et", "Accept all cookies", "Accept All & Close", "Accept cookies", "Accept necessary cookies", "Hyväksy kaikki", "Hyväksy kaikki evästeet", "Hyväksy evästeet",
            "Hyväksy vain välttämättömät",
        ] {
            assert_eq!(on(name, &shop), None, "{name}");
        }
        for name in ["Filtreyi onayla", "Filtreleri onayla", "Confirm filters", "Dil seçimini onayla", "Dili onayla", "Confirm language", "Vahvista kieli", "Harita türünü onayla", "Harita modunu onayla"] {
            assert_eq!(on(name, &[(TEXT, 0, "0 - 500 TL", "")]), None, "{name}");
        }
        // the same words about something else, and with nothing about cookies on the page
        for name in ["Dil kursunu onayla", "Haritadaki evi onayla", "Filtre kahveyi onayla", "Kabul et", "Onaylıyorum", "Approve", "Onay", "Üçünü Birden Onayla"] {
            assert!(on(name, &shop).is_some_and(|stakes| stakes.is_money), "{name}");
        }
        assert!(on("Tümünü kabul et", &[(TEXT, 0, "Toplam 100 TL", "")]).is_some());
        for name in ["Onaylanan takaslar", "Onay kodunu gir", "Siparişlerim", "Tamam", "Devam et"] {
            assert_eq!(on(name, &shop), None, "{name}");
        }
        // with neither money nor a day it is as before
        assert_eq!(on("Alışverişi tamamla", &[(TEXT, 0, "Sepet", ""), (TEXT, 0, "Ürün", "")]), None);
    }

    #[test]
    fn a_clock_that_runs_is_told_from_a_sum_that_changes() {
        let page = |texts: &[&str]| Stakes { is_money: texts.iter().any(|text| names_money(text)), lines: texts.iter().map(|text| (*text).to_owned()).collect() };
        let agreed = page(&["Toplam 340 TL", "04:59"]);
        assert!(agreed.still_hold(Some(&page(&["Toplam 340 TL", "04:21"])), Some(&page(&["Toplam 340 TL", "04:20"]))));
        // a fare that changes, also if it goes on changing
        assert!(!agreed.still_hold(Some(&page(&["Toplam 900 TL", "04:21"])), Some(&page(&["Toplam 900 TL", "04:20"]))));
        assert!(!agreed.still_hold(Some(&page(&["Toplam 341 TL", "04:21"])), Some(&page(&["Toplam 342 TL", "04:20"]))));
        // another hour that does not run, alone and beside a clock
        assert!(!page(&["11:00"]).still_hold(Some(&page(&["14:00"])), Some(&page(&["14:00"]))));
        assert!(!page(&["11:00", "04:59"]).still_hold(Some(&page(&["14:00", "04:21"])), Some(&page(&["14:00", "04:20"]))));
        assert!(!agreed.still_hold(None, None), "the page is another one");
    }

    #[test]
    fn nothing_on_a_page_breaks_it() {
        let huge = format!("{} TL", "9".repeat(5000));
        for text in ["", "₺", "₺₺₺5₺", "5\u{a0}", "İ5İTL", "ı5 ₺ı", ".5 TL", "٥ TL", "５ TL", "🍕5 TL🍕", "ß5 ßTL", ":.", "1:", ":11", "11:é0", "th", "-", "–", "1–", "'", "’ta", huge.as_str()] {
            let _ = (card(&[text]), on(text, &[(TEXT, 0, text, text)]));
        }
        let start = std::time::Instant::now();
        for text in ["1 ".repeat(1900), "Ocak ".repeat(780), "₺1".repeat(1900), "a".repeat(3900) + "1 TL"] {
            let _ = card(&[text.as_str(); 12]);
        }
        assert!(start.elapsed() < std::time::Duration::from_secs(5), "{:?}", start.elapsed());
    }
}
