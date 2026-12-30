//! Hides what no model may see before anybody reads a screen: passwords, codes, numbers of cards and accounts, keys of programs.
//!
//! iOS shows most passwords as dots, but not one it has just made up, nor one behind "show password". So a field that
//! was secret once stays secret, and so does whatever a page puts in its place; and while a page holds a secret no field on
//! it shows what the owner wrote.

use std::collections::HashSet;

use super::numbers::Noted;
use super::words::fold;
use super::stakes;
use crate::ax::{Element, ObjectRef, Rect, traits};

/// `XCUIElementType` numbers of what takes text.
const PASSWORD: i64 = 50;
const INPUTS: [i64; 4] = [45, 49, PASSWORD, 52];

/// Stands for a code, and for a piece of an account number.
const HIDDEN: &str = "••••";

/// What a secret field shows instead of its content. Whether there is something in it is all anybody needs to know.
pub const FILLED: &str = "(filled)";

const SECRET_WORDS: [&str; 29] = [
    "parola", "sifre", "password", "passwort", "salasana", "losenord", "pin ", "pinin", "pinkoodi", "pincode", "tunnusluku", "cvv", "cvc", "guvenlik kodu", "security code", "dogrulama kodu", "verification code",
    "passcode", "passphrase", "one time code", "one time pass", "otp ", "authentication code", "access code", "login code", "sign in code", "confirmation code", "social security", "ssn ",
];

/// Words next to which a short number is a code.
const CODE_WORDS: [&str; 12] = [" kod", " code", " sifre", " parola", " otp", " pin ", " dogrulama", " onay kod", " tek kullanimlik", " passcode", " one time pass", " verification"];

/// Whether the owner asks for a code himself, so that he may hear it.
pub fn asks_for_code(owner: &str) -> bool {
    let owner = fold(owner);
    [" kod", " code", " sifre"].iter().any(|word| owner.contains(word))
}

/// Whole numbers of accounts, each with the handle under which it is asked for. They are never printed.
#[derive(Default)]
struct Accounts(Vec<(u64, String)>);

impl std::fmt::Debug for Accounts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("(hidden)")
    }
}

/// The fields that held a secret once.
#[derive(Debug, Default)]
pub struct Secrets {
    fields: HashSet<ObjectRef>,
    /// What was written into them from the vault. A site often says it once more, as in "Hoş geldin, deniz.ornek".
    texts: Vec<String>,
    /// Where they stood on the page that was read last. Many pages show a password by putting another field in its place.
    places: Vec<Rect>,
    /// The account numbers that were cut down, so that the phone can put one where it belongs. In memory only.
    accounts: Accounts,
}

impl Secrets {
    pub fn contains(&self, field: &ObjectRef) -> bool {
        self.fields.contains(field)
    }

    /// From before something of the vault is written into a field.
    pub fn hide(&mut self, field: ObjectRef, text: &str) {
        /// A shorter one, such as a size, stands in half of all words.
        const LONG_ENOUGH: usize = 4;
        self.fields.insert(field);
        if text.chars().count() >= LONG_ENOUGH && !self.texts.iter().any(|known| known == text) {
            self.texts.push(text.to_owned());
        }
    }

    /// The text without what was written from the vault, and whether anything of it was there.
    fn without_texts(&self, text: String) -> (String, bool) {
        let shown = self.texts.iter().fold(text.clone(), |shown, secret| shown.replace(secret, HIDDEN));
        let is_changed = shown != text;
        (shown, is_changed)
    }

    /// The handle of a number, the same for the same number. `None` for one that was written from the vault: that stays there.
    fn keep(&mut self, number: String) -> Option<u64> {
        let compact = |text: &str| text.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_uppercase();
        if self.texts.iter().any(|secret| compact(secret).contains(&number)) {
            return None;
        }
        if let Some((id, _)) = self.accounts.0.iter().find(|(_, known)| *known == number) {
            return Some(*id);
        }
        let id = rand::random();
        self.accounts.0.push((id, number));
        Some(id)
    }

    /// The text with the whole number in the place of its mask, for every one of these handles. `None` if one of them is not known here.
    pub fn whole(&self, text: &str, ids: &[u64]) -> Option<String> {
        ids.iter().try_fold(text.to_owned(), |text, id| {
            let (_, number) = self.accounts.0.iter().find(|(known, _)| known == id)?;
            Some(text.replace(&mask_of(number), number))
        })
    }

    fn stood_at(&self, frame: &Rect) -> bool {
        const ROUGHLY: f64 = 12.0;
        let is_near = |place: &Rect| (place.x - frame.x).abs() < ROUGHLY && (place.y - frame.y).abs() < ROUGHLY && (place.height - frame.height).abs() < ROUGHLY;
        self.places.iter().any(is_near)
    }
}

/// A page after concealing: its elements, whether it holds a secret field, and whether a number or a code was cut out of
/// its texts. The last two are not the same: a masked number stands there as plain text, with no field at all.
pub struct Concealed {
    pub elements: Vec<Element>,
    pub has_secret: bool,
    pub has_masked_number: bool,
    /// The account numbers among what was cut, without saying yet where this page is.
    pub accounts: Vec<Noted>,
}

/// The page without its secrets. `known` are fields that were secret before; the new ones are added to it.
pub fn conceal(elements: Vec<Element>, known: &mut Secrets, may_show_codes: bool) -> Concealed {
    let is_input = |element: &Element| INPUTS.contains(&element.kind) || element.has(traits::TEXT_FIELD) || element.has(traits::SEARCH_FIELD);
    let is_secret = |element: &&Element| element.kind == PASSWORD || known.contains(&element.object) || (is_input(element) && (speaks_of_secret(element) || known.stood_at(&element.frame)));
    let secrets: Vec<(ObjectRef, Rect)> = elements.iter().filter(is_secret).map(|element| (element.object, element.frame)).collect();
    let has_secret = !secrets.is_empty();
    known.places = secrets.iter().map(|(_, frame)| *frame).collect();
    known.fields.extend(secrets.into_iter().map(|(field, _)| field));
    let mut accounts = Vec::new();
    let hide = |element: Element| {
        let is_web = element.has(traits::WEB);
        let is_hidden = known.contains(&element.object) || (has_secret && is_input(&element) && !(is_address(&element) && is_site(&element.value)) && !stakes::is_amount(&element.label, &element.value));
        let (value, value_masked) = match (is_hidden, element.value.is_empty()) {
            (true, false) => (FILLED.to_owned(), false),
            (true, true) => (String::new(), false),
            (false, _) => {
                let (value, masked, numbers) = masked_numbers(&element.value, may_show_codes);
                accounts.extend(numbers.into_iter().map(|number| (number, is_web)));
                (value, masked)
            }
        };
        // iOS puts the content of some fields into their name
        let label = if is_hidden && !element.value.is_empty() { element.label.replace(&element.value, "") } else { element.label };
        let (label, label_masked, numbers) = masked_numbers(&label, may_show_codes);
        accounts.extend(numbers.into_iter().map(|number| (number, is_web)));
        let ((value, value_hidden), (label, label_hidden)) = (known.without_texts(value), known.without_texts(label));
        (Element { label, value, ..element }, value_masked || label_masked || value_hidden || label_hidden)
    };
    let (elements, masked): (Vec<Element>, Vec<bool>) = elements.into_iter().map(hide).unzip();
    let (elements, joined_masked) = joined(elements);
    let noted = |(number, is_web): (String, bool)| {
        let mask = mask_of(&number);
        known.keep(number).map(|id| Noted { mask, id, is_web, from: None })
    };
    let accounts = accounts.into_iter().filter_map(noted).collect();
    Concealed { elements, has_secret, has_masked_number: joined_masked || masked.into_iter().any(|masked| masked), accounts }
}

/// Where a browser shows the address of the page.
fn is_address(element: &Element) -> bool {
    let name = fold(&format!("{} {}", element.label, element.identifier));
    element.kind == 45 || element.has(traits::SEARCH_FIELD) || [" adres", " address", " url"].iter().any(|word| name.contains(word))
}

/// What a browser's address field shows, "trendyol.com". It is no secret, and whoever signs in has to know it.
fn is_site(value: &str) -> bool {
    value.contains('.') && !value.contains(['@', ' ']) && value.split('.').all(|part| !part.is_empty()) && value.chars().filter(char::is_ascii_digit).count() < 4
}

/// Safari takes the middle of an account number for a telephone number and makes a link of it, so that the number
/// stands in several pieces.
fn joined(mut elements: Vec<Element>) -> (Vec<Element>, bool) {
    let (mut is_inside, mut masked) = (false, false);
    for element in &mut elements {
        let label = element.label.trim_end();
        let digits = label.chars().filter(char::is_ascii_digit).count();
        let is_digits_only = digits > 0 && label.chars().all(|c| c.is_ascii_digit() || c.is_whitespace() || c == '-');
        if is_inside && is_digits_only {
            element.label = HIDDEN.to_owned();
            masked = true;
            continue;
        }
        let end: Vec<char> = label.strip_suffix('-').unwrap_or(label).chars().rev().take(5).collect();
        let is_country = |letters: &[char]| letters.iter().all(char::is_ascii_uppercase) || (letters.iter().all(char::is_ascii_lowercase) && end.get(4).is_none_or(|before| !before.is_alphanumeric()));
        is_inside = end.len() >= 4 && end[0].is_ascii_digit() && end[1].is_ascii_digit() && is_country(&end[2..4]);
    }
    (elements, masked)
}

fn speaks_of_secret(element: &Element) -> bool {
    let name = fold(&format!("{} {} {}", element.label, element.placeholder, element.identifier));
    SECRET_WORDS.iter().any(|word| name.contains(&format!(" {word}")))
}

/// A text with card and account numbers cut down to their last four digits, and without codes.
pub fn without_numbers(text: &str, may_show_codes: bool) -> String {
    masked_numbers(text, may_show_codes).0
}

/// Whether something was cut out of this text before it came here. An ordinary "Daha fazla…" is no such mark.
pub fn shows_a_mask(text: &str) -> bool {
    let is_number = |rest: &str| rest.chars().take_while(char::is_ascii_digit).count() == 4;
    text.contains(HIDDEN) || text.split('…').skip(1).any(is_number)
}

/// The same, and whether anything was cut out. A code the owner asked for is shown, so nothing is cut and it counts for
/// nothing here; a card or account number is cut either way.
fn masked_numbers(text: &str, may_show_codes: bool) -> (String, bool, Vec<String>) {
    let may_hold_a_key = KEYS.iter().map(|(start, _)| *start).chain(AMAZON.0).any(|start| text.contains(start));
    if !may_hold_a_key && !text.bytes().any(|byte| byte.is_ascii_digit()) {
        return (text.to_owned(), false, Vec::new());
    }
    let folded = fold(text);
    let is_about_code = !may_show_codes && CODE_WORDS.iter().any(|word| folded.contains(word));
    let characters: Vec<char> = text.chars().collect();
    let mut shown = String::with_capacity(text.len());
    let (mut at, mut masked, mut accounts) = (0, false, Vec::new());
    while at < characters.len() {
        let is_start = at == 0 || !characters[at - 1].is_alphanumeric();
        let account = || iban(&characters[at..]).map(|(length, number)| (length, mask_of(&number)));
        let number = || account().or_else(|| card(&characters[at..])).or_else(|| if is_about_code { code(&characters[at..]) } else { None }).filter(|(length, _)| !is_sum(&characters, at, at + length));
        if is_start && let Some((length, instead)) = key(&characters[at..]).or_else(number) {
            if let Some((_, number)) = iban(&characters[at..]).filter(|(_, number)| mask_of(number) == instead) {
                accounts.push(number);
            }
            shown.push_str(&instead);
            at += length;
            masked = true;
        } else {
            shown.push(characters[at]);
            at += 1;
        }
    }
    (shown, masked, accounts)
}

/// How the keys begin with which a program signs in, and how long such a one is at least: Anthropic, OpenAI and OpenRouter, Stripe, GitHub, GitLab, Slack, Tailscale, signed
/// tokens, Google, Hugging Face and npm. Names in a program begin like the last two, so those have to be as long as a real one. Many keys are letters and nothing else.
const KEYS: [(&str, usize); 23] = [
    ("sk-", 20), ("sk_live_", 20), ("sk_test_", 20), ("rk_live_", 20), ("ghp_", 20), ("gho_", 20), ("ghu_", 20), ("ghs_", 20), ("ghr_", 20), ("github_pat_", 20), ("glpat-", 20), ("xoxa-", 20),
    ("xoxb-", 20), ("xoxe-", 20), ("xoxe.", 20), ("xoxp-", 20), ("xoxs-", 20), ("xapp-", 20), ("tskey-", 20), ("eyJ", 20), ("AIza", 35), ("hf_", 34), ("npm_", 40),
];
/// Amazon's begin like words do, but are always of this length, in capitals and digits.
const AMAZON: ([&str; 2], usize) = (["AKIA", "ASIA"], 20);

/// Whoever has such a key pays and reads in its owner's name, so nobody sees it, not even when he asks for a code.
fn key(text: &[char]) -> Option<(usize, String)> {
    let begins = |start: &str| text.iter().copied().take(start.len()).eq(start.chars());
    let run = text.iter().take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')).count();
    let length = run - text[..run].iter().rev().take_while(|c| **c == '.').count();
    let is_amazon = || AMAZON.0.into_iter().any(begins) && length == AMAZON.1 && text[..length].iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    (KEYS.iter().any(|(start, shortest)| length >= *shortest && begins(start)) || is_amazon()).then(|| (length, HIDDEN.to_owned()))
}

/// The runs of digits at the beginning, spaces and dashes between them left out, and how many characters each takes: all of it first, then the
/// shorter ones that end at a separator, because another number may follow, such as the date behind a card. A dot counts only after one of the
/// groups that `dotted` names, so that dates and prices stay what they are.
fn digits(text: &[char], most: usize, dotted: &[usize]) -> Vec<(Vec<char>, usize)> {
    let (mut found, mut length, mut group) = (Vec::new(), 0, 0);
    let mut shorter = Vec::new();
    for (at, character) in text.iter().enumerate() {
        match character {
            digit if digit.is_ascii_digit() && found.len() < most => {
                if length != at {
                    shorter.push((found.clone(), length));
                }
                group = if length == at { group + 1 } else { 1 };
                found.push(*digit);
                length = at + 1;
            }
            // one separator at a time
            ' ' | '-' | '\u{a0}' if length == at && !found.is_empty() => {}
            '.' if length == at && dotted.contains(&group) => {}
            _ => break,
        }
    }
    std::iter::once((found, length)).chain(shorter.into_iter().rev()).collect()
}

fn last_four(number: &[char]) -> String {
    format!("…{}", number[number.len().saturating_sub(4)..].iter().collect::<String>())
}

/// How many digits stand together on a card: 4 4 4 4, or 4 6 5.
const CARD_GROUPS: [usize; 2] = [4, 6];

/// What follows after a dot may be another field, so without it the number is looked at once more.
fn card(text: &[char]) -> Option<(usize, String)> {
    digits(text, 19, &CARD_GROUPS).into_iter().chain(digits(text, 19, &[])).find_map(card_among)
}

fn card_among((number, length): (Vec<char>, usize)) -> Option<(usize, String)> {
    // the check digit every card number carries keeps telephone and order numbers readable
    let sum: u32 = number.iter().rev().enumerate().map(|(at, digit)| {
        let digit = digit.to_digit(10).unwrap_or(0) * if at % 2 == 1 { 2 } else { 1 };
        digit / 10 + digit % 10
    }).sum();
    (number.len() >= 13 && sum.is_multiple_of(10) && number.iter().any(|digit| *digit != '0')).then(|| (length, last_four(&number)))
}

/// What is left of an account number: its country and its last four.
fn mask_of(number: &str) -> String {
    let characters: Vec<char> = number.chars().collect();
    format!("{}{}", characters.iter().take(2).collect::<String>(), last_four(&characters))
}

/// How many characters the number takes, and the number without its spaces.
fn iban(text: &[char]) -> Option<(usize, String)> {
    let is_country = text.len() > 14 && text[0].is_ascii_alphabetic() && text[1].is_ascii_alphabetic() && text[2].is_ascii_digit() && text[3].is_ascii_digit();
    if !is_country {
        return None;
    }
    let (mut found, mut ends) = (Vec::new(), Vec::new());
    for (at, character) in text.iter().enumerate() {
        match character {
            c if (c.is_ascii_alphabetic() || c.is_ascii_digit()) && found.len() < 34 => {
                found.push(c.to_ascii_uppercase());
                ends.push(at + 1);
            }
            ' ' | '-' | '\u{a0}' if ends.last() == Some(&at) => {}
            _ => break,
        }
    }
    // In small letters a word with digits in it would be taken for an account, so there the check digits decide; and a
    // word after the number is no part of it, so a shorter run that ends at a separator may be the account.
    let check = |number: &[char]| number.iter().skip(4).chain(&number[..4]).fold(0, |rest, c| {
        let value = c.to_digit(36).unwrap_or(0);
        if value < 10 { (rest * 10 + value) % 97 } else { (rest * 100 + value) % 97 }
    });
    let is_small = |count: usize| text[..ends[count - 1]].iter().any(char::is_ascii_lowercase);
    // small letters right behind capitals are a word that sticks to the number
    let is_boundary = |count: usize| count == 34 || text.get(ends[count - 1]).is_none_or(|next| !next.is_ascii_alphanumeric() || (next.is_ascii_lowercase() && !is_small(count)));
    let count = (15..=found.len()).rev().find(|&count| is_boundary(count) && (!is_small(count) || check(&found[..count]) == 1))?;
    Some((ends[count - 1], found[..count].iter().collect()))
}

/// "Kodunu girdin, toplam 1250 TL": with a currency beside it a number is no code, and he has to hear the sum.
fn is_sum(text: &[char], from: usize, to: usize) -> bool {
    let is_space = |c: &&char| c.is_whitespace();
    let after: String = text[to..].iter().skip_while(is_space).take_while(|c| c.is_alphabetic()).collect();
    let next = text[to..].iter().find(|c| !c.is_whitespace());
    let last = text[..from].iter().rev().find(|c| !c.is_whitespace());
    stakes::names_a_currency(&after) || [next, last].into_iter().flatten().any(|c| stakes::is_sign(*c))
}

/// Four to eight digits on their own, "123-456" and "G-123456" too.
fn code(text: &[char]) -> Option<(usize, String)> {
    let start = if text.len() > 2 && text[0].is_ascii_uppercase() && text[1] == '-' { 2 } else { 0 };
    let is_alone = |length: usize| {
        text.get(start + length).is_none_or(|next| !next.is_alphanumeric() && !matches!(next, ':' | '.' | '/' | ',')) || text.get(start + length + 1).is_none_or(|next| next.is_whitespace())
    };
    let mut runs = digits(&text[start..], 9, &[]).into_iter();
    runs.find(|(number, length)| (4..=8).contains(&number.len()) && is_alone(*length)).map(|(_, length)| (start + length, HIDDEN.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::screen::tests::element;

    /// A key can stand anywhere on a page that is read, as in a note or a message. Every key here is made up.
    #[test]
    fn keys_of_programs_are_hidden_whoever_asks() {
        // some of them are letters and nothing else
        for made_up in ["a1B2".repeat(9), "abCd".repeat(9)] {
            for start in ["sk-", "sk-ant-usr-", "sk_live_", "ghp_", "github_pat_", "glpat-", "xoxb-", "xoxe.xoxp-", "AIza", "hf_", "npm_", "eyJ", "tskey-auth-"] {
                for may_show_codes in [false, true] {
                    assert_eq!(without_numbers(&format!("Sunucu: {start}{made_up}, eski"), may_show_codes), "Sunucu: ••••, eski", "{start}{made_up}");
                }
            }
            // one with dots in it goes as a whole, and a dot that ends the sentence stays
            assert_eq!(without_numbers(&format!("eyJ{made_up}.{made_up}.{made_up}."), false), "••••.");
        }
        for body in ["QRST2345QRST2345", "QRSTUVWXQRSTUVWX"] {
            assert_eq!(without_numbers(&format!("AKIA{body}"), false), "••••");
        }
        // and there is no picture of a page with one
        let page = conceal(vec![element(48, 0, &format!("hf_{}", "abCd".repeat(9)), "", 1.0)], &mut Secrets::default(), false);
        assert!(page.has_masked_number && page.elements[0].label == HIDDEN);
        // what only begins like one stays
        for text in [
            "sk-learn 1.4 kur", "hf_2 deneme", "hf_hub_download_and_cache", "npm_config_registry_url", "AKIA 24 saat açık", "ASIA-PACIFIC-SUMMITS", "ASIAPACIFICCONFERENCE", "xoxo-gossip-girl-wallpaper", "eyJ1",
            "https://ornek.fi/ask-12345678901234567890", "Task-20261230-toplantı-notları-son",
        ] {
            assert_eq!(without_numbers(text, false), text);
        }
    }

    #[test]
    fn numbers_of_cards_and_accounts_are_cut_down() {
        let shown = |text: &str| without_numbers(text, false);
        assert_eq!(shown("Kart 4242 4242 4242 4242, son 04/29"), "Kart …4242, son 04/29");
        assert_eq!(shown("Kart 4242 4242 4242 4242 04/29"), "Kart …4242 04/29");
        assert_eq!(shown("4242 4242 4242 4242 123"), "…4242 123");
        assert_eq!(shown("4242424242424242 04 29"), "…4242 04 29");
        assert_eq!(shown("3782 822463 10005 12/28"), "…0005 12/28");
        assert_eq!(shown("IBAN: TR33 0006 1005 1978 6457 8413 26 kopyala"), "IBAN: TR…1326 kopyala");
        assert_eq!(shown("FI2112345600000785"), "FI…0785");
        assert_eq!(shown("Kart 4242.4242.4242.4242."), "Kart …4242.");
        assert_eq!(shown("Kart: 4242 4242 4242 4242.123"), "Kart: …4242.123");
        assert_eq!(shown("iban: tr33 0006 1005 1978 6457 8413 26"), "iban: TR…1326");
        assert_eq!(shown("IBAN TR33-0006-1005-1978-6457-8413-26"), "IBAN TR…1326");
        assert_eq!(shown("fi21-1234-5600-0007-85"), "FI…0785");
        assert_eq!(shown("tr33 0006 1005 1978 6457 8413 26 kopyala"), "TR…1326 kopyala");
        assert_eq!(shown("TR330006100519786457841326kopyala"), "TR…1326kopyala");
        assert!(["Kart …4242, son 04/29", "FI…0785", "Kod: ••••"].into_iter().all(shows_a_mask));
        assert!(!["Daha fazla…", "Yükleniyor… 12", "24.12.2026"].into_iter().any(shows_a_mask));
        // what only looks similar stays
        for text in ["0532 123 45 67", "+358 40 123 4567", "Sipariş 1234567890123", "Sipariş 9876.5432.10", "24.12.2026 14:30", "12.03.2027", "Saat 09.45", "1.250,00 TL", "1.299,99 €", "iOS 27.2", "Sürüm 3.14.159", "1234.5678.9012.3456", "ab12 c345 6789 0123", "2 yeni mesaj", "30.06.2027 01.07.2027"] {
            assert_eq!(shown(text), text);
        }
    }

    #[test]
    fn a_number_that_is_cut_down_is_kept_under_a_handle_and_never_printed() {
        let mut known = Secrets::default();
        let mut read = |text: &str| conceal(vec![element(48, 0, text, "", 1.0)], &mut known, false).accounts;
        let first = read("IBAN ZZ21 1357 9246 8013 5792 4680");
        let again = read("zz21135792468013579 24680, ZZ21135792468013579 24680");
        assert_eq!((first.len(), first[0].mask.as_str()), (1, "ZZ…4680"));
        // the same number keeps its handle, however it is written
        let other = read("ZZ57 8642 1111 2222 3333 4680");
        assert!(again.iter().all(|noted| noted.id == first[0].id) && other[0].id != first[0].id);
        assert!(read("Kart 4242 4242 4242 4242, kod 4680").is_empty());
        assert_eq!(known.whole("Kira ZZ…4680", &[first[0].id]).as_deref(), Some("Kira ZZ2113579246801357924680"));
        assert_eq!(known.whole("ZZ…4680", &[first[0].id.wrapping_add(1)]), None);
        assert!(!format!("{known:?}").contains("1357"));
        // what was written from the vault stays there
        let mut vault = Secrets::default();
        vault.hide(ObjectRef { pid: 1, id: 1, is_app: false }, "ZZ21 1357 9246 8013 5792 4680");
        assert!(conceal(vec![element(48, 0, "ZZ21135792468013579 24680", "", 1.0)], &mut vault, false).accounts.is_empty());
    }

    #[test]
    fn codes_are_shown_only_to_somebody_who_asks_for_them() {
        assert_eq!(without_numbers("Doğrulama kodunuz 482913. Kimseyle paylaşmayın.", false), "Doğrulama kodunuz ••••. Kimseyle paylaşmayın.");
        assert_eq!(without_numbers("G-482913 is your Google verification code", false), "•••• is your Google verification code");
        assert_eq!(without_numbers("Kod: 482 913", false), "Kod: ••••");
        assert_eq!(without_numbers("Kodunuz 482913 14:30'a kadar geçerli", false), "Kodunuz •••• 14:30'a kadar geçerli");
        assert_eq!(without_numbers("Kodunuz 482913 0850 222 00 00", false).matches("482913").count(), 0);
        assert_eq!(without_numbers("Doğrulama kodunuz 482913", true), "Doğrulama kodunuz 482913");
        assert_eq!(without_numbers("Toplantı 1430'da", false), "Toplantı 1430'da");
        assert!(asks_for_code("Son gelen kodu söyle") && !asks_for_code("Son gelen mesajı oku"));
    }

    #[test]
    fn a_password_stays_hidden_when_the_page_shows_it() {
        let mut known = Secrets::default();
        let field = |kind: i64, label: &str, value: &str, y: f64| element(kind, 0, label, value, y);
        let page = conceal(vec![field(49, "E-posta", "a@b.c", 1.0), field(50, "Parola", "••••••", 2.0), field(9, "Giriş Yap", "", 3.0)], &mut known, false);
        assert_eq!(page.elements.iter().map(|element| element.value.as_str()).collect::<Vec<_>>(), [FILLED, FILLED, ""]);
        // the same field after "show password" is an ordinary one with the text in it
        let page = conceal(vec![field(49, "", "gizli-Parola1", 2.0)], &mut known, false);
        assert_eq!(page.elements[0].value, FILLED);
        // so is another one in its place, whatever it is called, but not one elsewhere on the next page
        let shown = |kind: i64, id: u64, y: f64| Element { object: ObjectRef { pid: 9, id, is_app: false }, ..field(kind, "", "kedi.kopek.99", y) };
        conceal(vec![shown(50, 70, 300.0)], &mut known, false);
        assert_eq!(conceal(vec![shown(49, 71, 300.0)], &mut known, false).elements[0].value, FILLED);
        assert_eq!(conceal(vec![shown(49, 72, 500.0)], &mut known, false).elements[0].value, "kedi.kopek.99");
        // and one that iOS filled calls itself a password
        let page = conceal(vec![field(49, "Yeni şifre", "hyfGo2-xevmap", 9.0)], &mut Secrets::default(), false);
        assert_eq!(page.elements[0].value, FILLED);
        // the site is no secret, and an account number in pieces still is one
        let page = conceal(vec![field(50, "Parola", "••", 1.0), field(49, "Adres", "trendyol.com", 2.0), field(48, "IBAN TR33", "", 3.0), field(42, "0006 1005 1978 6457", "", 4.0), field(48, "8413 26", "", 5.0), field(48, "3 gün", "", 6.0)], &mut Secrets::default(), false);
        assert_eq!(page.elements[1].value, "trendyol.com");
        assert_eq!(page.elements[2..].iter().map(|element| element.label.as_str()).collect::<Vec<_>>(), ["IBAN TR33", "••••", "••••", "3 gün"]);
        assert!(page.has_secret && page.has_masked_number, "both privacy indicators must follow the concealed page");
        let labels = |first: &str, second: &str| conceal(vec![field(48, first, "", 1.0), field(48, second, "", 2.0)], &mut Secrets::default(), false).elements[1].label.clone();
        assert_eq!((labels("iban tr33", "0006 1005"), labels("IBAN TR33-", "0006-1005")), ("••••".into(), "••••".into()));
        assert_eq!(labels("Kanal24", "12"), "12");
        // where there is no secret, nothing is hidden
        let page = conceal(vec![field(49, "Mesaj", "Geliyorum", 1.0)], &mut Secrets::default(), false);
        assert_eq!(page.elements[0].value, "Geliyorum");
        assert!(!page.has_secret && !page.has_masked_number, "an ordinary message must not carry a privacy indicator");
    }
}
