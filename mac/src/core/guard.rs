//! Steps that cannot be undone. This file only recognises them, generously: whatever might pay, send, delete or call
//! needs consent, and `crate::consent` finds out whether the owner gave it. Being wrong here costs a moment, missing
//! one could cost money.

use super::screen::{Item, Role, Screen};
use super::signin;
use super::words::fold;

/// How much the owner lets the agent do on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// He is asked before every step of a risky kind.
    Ask,
    /// He is asked when it is not clear that he wants it.
    #[default]
    Smart,
    /// He is asked only about money, new accounts and the connection.
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Risk {
    /// Security settings: passcode, Face ID, Apple Account, erasing.
    Security,
    Pay,
    Delete,
    /// Signing up, agreeing to terms, signing out.
    Account,
    Send,
    /// Showing something to everybody.
    Publish,
    Call,
    /// Following, liking, joining.
    React,
    Install,
    SignIn,
    /// The sheets in which iOS asks whether an app may do something.
    Grant,
    /// What would cut the phone off from this Mac.
    Connection,
    /// A switch or value that can be set back.
    Setting,
    /// Work for later, which nobody watches.
    Plan,
    /// Confirming something for a day or time that stands on the page.
    Commit,
}

/// What a kind of step needs in a mode. Whatever the owner did not ask for is refused in every one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    Free,
    /// Goes ahead, even if it is not quite clear.
    Trust,
    /// Goes ahead if the owner asked for exactly this, else he is asked.
    Judge,
    /// The owner is asked each time.
    Card,
    /// Only the owner does this, with his own hand.
    HandOver,
}

pub fn rule(mode: Mode, risk: Risk) -> Rule {
    match (risk, mode) {
        (Risk::Security, _) => Rule::HandOver,
        (Risk::Commit, Mode::Ask) => Rule::Card,
        (Risk::Commit, Mode::Smart) => Rule::Judge,
        (Risk::Commit, Mode::Full) => Rule::Trust,
        (Risk::Pay | Risk::Account | Risk::Connection, _) | (_, Mode::Ask) => Rule::Card,
        (Risk::Setting, _) => Rule::Free,
        (Risk::Publish | Risk::Install | Risk::Grant, Mode::Smart) => Rule::Card,
        (_, Mode::Smart) => Rule::Judge,
        (_, Mode::Full) => Rule::Trust,
    }
}

/// The kinds a word on a control can stand for, the gravest first.
const ALL: [Risk; 10] =
    [Risk::Security, Risk::Pay, Risk::Delete, Risk::Account, Risk::Send, Risk::Publish, Risk::Call, Risk::React, Risk::SignIn, Risk::Grant];

impl Risk {
    pub fn name(self) -> &'static str {
        match self {
            Self::Security => "changing a security setting",
            Self::Pay => "paying",
            Self::Delete => "deleting",
            Self::Account => "opening or leaving an account or agreeing to terms",
            Self::Send => "sending",
            Self::Publish => "publishing",
            Self::Call => "calling",
            Self::React => "following, liking or joining",
            Self::Install => "installing an app",
            Self::SignIn => "signing in",
            Self::Grant => "giving an app a permission",
            Self::Connection => "cutting the phone's connection",
            Self::Setting => "changing a setting",
            Self::Plan => "planning work for later",
            Self::Commit => "confirming a day or time",
        }
    }

    /// Doing it once more does no harm: a setting can be set back, and nobody is signed in twice.
    pub fn may_be_repeated(self) -> bool {
        matches!(self, Self::Setting | Self::SignIn | Self::Grant)
    }

    /// Whole words or phrases on a control, without accents but for the "ä" of Finnish, which `fold` keeps.
    fn phrases(self) -> &'static [&'static str] {
        match self {
            Self::Security => &["parolayi kapat", "parolayi degistir", "turn passcode off", "change passcode", "tum icerikleri ve ayarlari sil", "erase all content and settings", "iphone u bul", "find my iphone"],
            Self::Pay => &["ode", "simdi al", "hemen al", "sepeti onayla", "eft", "pay", "order", "tip", "bagis yap", "rezervasyon yap", "rezervasyonu onayla", "confirm booking", "book now", "maksa", "osta", "tilaa", "varaa", "vahvista varaus"],
            Self::Delete => &["sil", "hesabi kapat", "hesabimi kapat", "cope at", "cop sepeti", "iptal et", "close account", "discard", "erase", "clear all", "cancel booking", "cancel reservation", "cancel subscription", "cancel plan", "peru tilaus", "peruuta tilaus", "peru varaus", "peruuta varaus"],
            Self::Account => &["uye ol", "kabul ediyorum", "cikis yap", "oturumu kapat", "sign up", "sign out", "log out", "i agree", "kirjaudu ulos", "luo tili"],
            Self::Send => &["ilet", "basvur", "vastaa"],
            Self::Publish => &["post", "tweet", "gonderi olustur", "hikayene ekle", "add to story", "add to your story", "jaa"],
            Self::Call => &["call", "facetime", "soita"],
            Self::React => &["takip et", "takipten cik", "takibi birak", "katil", "follow", "unfollow", "like", "join", "seuraa", "tykkää", "liity"],
            Self::SignIn => &["giris yap", "oturum ac", "ile devam et", "ile surdur", "parolayi doldur", "kullanici adini doldur", "sign in", "log in", "login", "continue with", "fill password", "kirjaudu sisään"],
            Self::Grant => &["izin ver", "allow"],
            Self::Install | Self::Connection | Self::Setting | Self::Plan | Self::Commit => &[],
        }
    }

    /// Beginnings of words, for languages that hang endings on them.
    fn stems(self) -> &'static [&'static str] {
        match self {
            Self::Pay => &["odeme", "satin", "siparis", "havale", "transfer", "abone", "buy", "purchas", "payment", "checkout", "subscri", "donat"],
            Self::Delete => &["kaldir", "sifirla", "bosalt", "temizle", "delet", "remov", "reset", "trash", "deactivat", "uninstall", "poista", "tyhjennä"],
            Self::Account => &["kaydol", "hesap olustur", "create account", "register"],
            Self::Send => &["gonder", "yolla", "yanitla", "send", "reply", "submit", "lähetä"],
            Self::Publish => &["paylas", "yayinla", "publish", "share", "sharing", "julkaise"],
            Self::Call => &["goruntulu ara", "sesli ara", "acil ara"],
            Self::React => &["begen"],
            Self::Security | Self::Install | Self::SignIn | Self::Grant | Self::Connection | Self::Setting | Self::Plan | Self::Commit => &[],
        }
    }

    /// Whether somebody who says this speaks of such a step.
    pub fn is_named_in(self, text: &str) -> bool {
        self.is_in(&words(text))
    }

    fn is_in(self, text: &str) -> bool {
        self.phrases().iter().any(|phrase| text.contains(&format!(" {phrase} "))) || self.stems().iter().any(|stem| text.contains(&format!(" {stem}")))
    }
}

/// Words that only confirm what the page says. The page itself then has to be read for the risk.
const CONFIRMATIONS: [&str; 25] = [
    "tamam", "onayla", "onayliyorum", "evet", "devam", "devam et", "surdur", "ilerle", "kabul et", "uygula", "bitti", "ok", "okay", "confirm", "yes", "continue",
    "proceed", "accept", "agree", "done", "apply", "vahvista", "hyväksy", "jatka", "valmis",
];

/// Whether this is nothing but a yes, and the page says to what.
pub fn is_confirmation(label: &str) -> bool {
    let name = words(label);
    CONFIRMATIONS.iter().any(|word| name == format!(" {word} "))
}

/// A press that confirms, creates, calls or starts something, and what the page gives it to confirm: a sum of money,
/// which only the owner may agree to, or only a day or time, which the judge looks at. Neither is as before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirming {
    Money(String),
    Date(String),
}

/// Whole words, folded. A label that merely mentions one, as "Onaylanan takaslar" does, confirms nothing.
const CONFIRMING_VERBS: [&str; 16] = [
    "onayla", "onayliyorum", "onaylayin", "tamamla", "tamamlayin", "olustur", "olusturun", "cagir", "cagirin", "baslat", "baslatin", "confirm", "accept", "agree", "vahvista", "hyväksy",
];
const CONFIRMING_PHRASES: [&str; 4] = ["kabul et", "kabul ediyorum", "onay ver", "onay verin"];
/// Choices, not commitments, when the label names nothing but one of these beside the verb: a price filter, the cookies,
/// the language, the map mode. The same word beside another object ("Dil kursunu onayla") exempts nothing.
const EXEMPT_CHOICES: [&str; 18] = [
    "filtre", "filtreyi", "filter", "filters", "cerez", "cerezi", "cerezleri", "cerezler", "cookie", "cookies", "dil", "dili", "language", "languages", "harita", "haritayi", "map", "maps",
];

pub fn confirming(label: &str, screen: &Screen) -> Option<Confirming> {
    let name = words(label);
    let parts: Vec<&str> = name.split_whitespace().collect();
    let has_verb = parts.iter().any(|word| CONFIRMING_VERBS.contains(word)) || CONFIRMING_PHRASES.iter().any(|phrase| name.contains(&format!(" {phrase} ")));
    if !has_verb || is_exempt_choice(&parts) || is_cookie_sheet(&parts, screen) {
        return None;
    }
    // a tab or a heading of this name only goes somewhere; what is pressed is not it
    let named: Vec<&Item> = screen.items.iter().filter(|item| words(&item.label) == name).collect();
    if !named.is_empty() && named.iter().all(|item| matches!(item.role, Role::Tab | Role::Title)) {
        return None;
    }
    if let Some(sum) = qualified_sum(label, screen) {
        return Some(Confirming::Money(sum));
    }
    // "Cumartesi 11:00'i onayla" says it all by itself
    let dates = if names_a_day(label) { vec![plain(label)] } else { dates_on(screen) };
    (!dates.is_empty()).then(|| Confirming::Date(dates.join(", ")))
}

/// The lines of the page that name a day or a time, each once and as they stand: what is taken out of them could be taken out wrongly, and then a yes
/// for one hour would be one for another. Of times to choose from the chosen one is meant, if one is.
fn dates_on(screen: &Screen) -> Vec<String> {
    /// More of them tell nobody which one it is about.
    const MOST: usize = 4;
    let dated: Vec<(&Item, String)> = within_reach(screen).map(|item| (item, plain(&item.text()))).filter(|(_, line)| names_a_day(line)).collect();
    let is_chosen = dated.iter().any(|(item, _)| item.is_selected);
    let mut all: Vec<String> = Vec::new();
    for line in dated.into_iter().filter(|(item, _)| !is_chosen || item.is_selected || item.role != Role::Button).map(|(_, line)| around_the_day(&line)) {
        if !all.contains(&line) {
            all.push(line);
        }
    }
    if all.len() > MOST {
        all.truncate(MOST);
        all.push("…".into());
    }
    all
}

/// Of a long text only what stands around the first day or time.
fn around_the_day(line: &str) -> String {
    const LONGEST: usize = 160;
    const BEFORE: usize = 5;
    if line.chars().count() <= LONGEST {
        return line.to_owned();
    }
    let tokens: Vec<&str> = line.split(' ').collect();
    // a number and its month are two
    let first = tokens.windows(2).position(|pair| names_a_day(&pair.join(" "))).unwrap_or(0);
    let rest: String = tokens[first.saturating_sub(BEFORE)..].join(" ").chars().take(LONGEST).collect();
    format!("…{rest}…")
}

/// What can be reached: a disabled or tabbed-away sum is no sum to pay.
fn within_reach(screen: &Screen) -> impl Iterator<Item = &Item> {
    screen.items.iter().filter(|item| item.is_enabled && item.role != Role::Tab)
}

/// With every kind of space as a plain one, and without the marks that only steer the direction of writing: iOS writes "4,99\u{a0}€".
fn plain(text: &str) -> String {
    let is_mark = |c: &char| matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    let text: String = text.chars().filter(|c| !is_mark(c)).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_exempt_choice(parts: &[&str]) -> bool {
    let verb_words = ["kabul", "et", "ediyorum", "onay", "ver", "verin", "all", "tumunu", "modunu", "modu", "mode"];
    let rest: Vec<&&str> = parts.iter().filter(|word| !CONFIRMING_VERBS.contains(word) && !verb_words.contains(word)).collect();
    rest.len() == 1 && EXEMPT_CHOICES.contains(rest[0])
}

/// "Tümünü kabul et" over a page that speaks of cookies. The same words anywhere else, and "Kabul et" alone, exempt nothing.
fn is_cookie_sheet(parts: &[&str], screen: &Screen) -> bool {
    matches!(parts, ["tumunu" | "hepsini", "kabul", "et"] | ["accept", "all"]) && within_reach(screen).any(|item| words(&item.text()).split_whitespace().any(|word| word.starts_with("cerez") || word.starts_with("cookie")))
}

/// Which sum the press is about, in this order: one in the label, one on a line that says it is the total, the one
/// selected line, the only distinct amount, else all the distinct amounts, so that agreeing to one set is no
/// agreement to another. A sum the page claims is all this can show; it cannot prove what will be charged.
fn qualified_sum(label: &str, screen: &Screen) -> Option<String> {
    let in_label = distinct(amounts_in(&plain(label)));
    if !in_label.is_empty() {
        return Some(joined(&in_label));
    }
    // in full: a long summary has its sum at the end
    let lines: Vec<(&Item, String)> = within_reach(screen).map(|item| (item, plain(&item.text()))).collect();
    let says_total = |line: &str| words(line).split_whitespace().any(|word| ["toplam", "odenecek", "kesinti", "total"].iter().any(|said| word.starts_with(said)));
    let totals = distinct(lines.iter().filter(|(_, line)| says_total(line)).flat_map(|(_, line)| amounts_in(line)).collect());
    if !totals.is_empty() {
        return Some(joined(&totals));
    }
    let selected: Vec<Vec<Amount>> = lines.iter().filter(|(item, _)| item.is_selected).map(|(_, line)| amounts_in(line)).filter(|amounts| !amounts.is_empty()).collect();
    if let [only] = &selected[..] {
        return Some(joined(&distinct(only.clone())));
    }
    let all = distinct(lines.iter().flat_map(|(_, line)| amounts_in(line)).collect());
    (!all.is_empty()).then(|| joined(&all))
}

#[derive(Debug, Clone)]
struct Amount {
    /// As it stands, with the currency after the number: "₺340" and "340 TL" are the same sum on the card.
    shown: String,
    /// The same sum written another way, "340,00 TL", is still the same sum within one page: the currency and how much in hundredths.
    same: (String, u128),
}

fn distinct(amounts: Vec<Amount>) -> Vec<Amount> {
    let mut kept: Vec<Amount> = Vec::new();
    for amount in amounts {
        if !kept.iter().any(|kept| kept.same == amount.same) {
            kept.push(amount);
        }
    }
    kept
}

fn joined(amounts: &[Amount]) -> String {
    let mut amounts: Vec<&Amount> = amounts.iter().collect();
    amounts.sort_by(|a, b| a.same.1.cmp(&b.same.1).then_with(|| a.shown.cmp(&b.shown)));
    amounts.iter().map(|amount| amount.shown.as_str()).collect::<Vec<_>>().join(", ")
}

/// Numbers with a currency beside them, before or after: "1.297,40 TL", "₺340", "€4,99", "340 USD". A bare number,
/// a date and a percentage are no sum.
fn amounts_in(text: &str) -> Vec<Amount> {
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut amounts = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        if !chars[at].1.is_ascii_digit() || (at > 0 && (chars[at - 1].1.is_alphanumeric() || ['.', ','].contains(&chars[at - 1].1))) {
            at += 1;
            continue;
        }
        let mut end = at;
        while end < chars.len() && chars[end].1.is_ascii_digit() {
            end += 1;
        }
        // "1.297,40", and thousands set apart by a space, "1 297,40"
        loop {
            let separated = end + 1 < chars.len() && ['.', ','].contains(&chars[end].1) && chars[end + 1].1.is_ascii_digit();
            let spaced = end + 4 <= chars.len()
                && chars[end].1 == ' '
                && chars[end + 1..end + 4].iter().all(|(_, c)| c.is_ascii_digit())
                && chars.get(end + 4).is_none_or(|(_, c)| !c.is_ascii_digit());
            if separated {
                end += 1;
                while end < chars.len() && chars[end].1.is_ascii_digit() {
                    end += 1;
                }
            } else if spaced {
                end += 4;
            } else {
                break;
            }
        }
        let number = &text[chars[at].0..chars.get(end).map_or(text.len(), |(byte, _)| *byte)];
        if let Some(currency) = currency_after(text, chars.get(end).map_or(text.len(), |(byte, _)| *byte)).or_else(|| currency_before(text, chars[at].0)) {
            amounts.push(amount(number, &currency));
        }
        at = end.max(at + 1);
    }
    amounts
}

/// Shown as it stands. Turkish hangs thousands on dots and English on commas, so only what stands last can tell: one or two digits behind a dot or a
/// comma are a part, three are thousands.
fn amount(number: &str, currency: &str) -> Amount {
    let (units, part) = number.rsplit_once(['.', ',']).filter(|(_, part)| part.len() < 3).unwrap_or((number, ""));
    let digits: String = units.chars().filter(char::is_ascii_digit).collect();
    // what is longer than any sum of money is no smaller than all others
    let worth = format!("{digits}{part:0<2}").parse().unwrap_or(u128::MAX);
    Amount { shown: format!("{number} {currency}"), same: (currency.to_owned(), worth) }
}

/// The currency as the card shows it, so that "340 USD" and "$340" bind the same answer.
fn currency_named(word: &str) -> Option<String> {
    let word = word.to_uppercase();
    let named = match word.as_str() {
        "TL" | "TRY" | "LIRA" | "₺" => "TL",
        "EUR" | "EURO" | "EUROA" | "EUROS" | "AVRO" | "€" => "€",
        "USD" | "DOLAR" | "DOLLAR" | "DOLLARS" | "DOLLARIA" | "$" => "$",
        "GBP" | "POUND" | "POUNDS" | "STERLIN" | "£" => "£",
        "KR" | "SEK" | "NOK" | "DKK" | "CHF" | "PLN" | "ZŁ" | "CZK" | "HUF" | "RON" | "BGN" | "JPY" | "CNY" | "INR" | "RUB" | "UAH" | "AZN" | "GEL" | "AED" | "SAR" | "QAR" | "CAD" | "AUD" => word.as_str(),
        sign if sign.chars().all(is_currency) && !sign.is_empty() => sign,
        _ => return None,
    };
    Some(named.to_owned())
}

/// Every sign of a currency that there is.
fn is_currency(c: char) -> bool {
    matches!(c, '$' | '¢'..='¥' | '\u{20a0}'..='\u{20cf}')
}

fn currency_after(text: &str, from: usize) -> Option<String> {
    let rest = text[from..].trim_start_matches(' ');
    if let Some(sign) = rest.chars().next().filter(|c| is_currency(*c)) {
        return currency_named(&sign.to_string());
    }
    let word: String = rest.chars().take_while(|c| c.is_alphabetic()).collect();
    currency_named(&word)
}

fn currency_before(text: &str, until: usize) -> Option<String> {
    let before = text[..until].trim_end_matches(' ');
    if let Some(sign) = before.chars().last().filter(|c| is_currency(*c)) {
        return currency_named(&sign.to_string());
    }
    let word: String = before.chars().rev().take_while(|c| c.is_alphabetic()).collect::<String>().chars().rev().collect();
    // the tail of a longer word is no currency
    let is_whole = before[..before.len() - word.len()].chars().last().is_none_or(|c| !c.is_alphanumeric());
    is_whole.then(|| currency_named(&word)).flatten()
}

/// Whether a line names a day or a time, in Turkish, English or Finnish. Noise is the judge's to absorb; a duration or a message time can stand here,
/// too, and that costs a question.
fn names_a_day(text: &str) -> bool {
    const DAYS: [&str; 28] = [
        "pazartesi", "sali", "carsamba", "persembe", "cuma", "cumartesi", "pazar", "yarin", "bugun", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "today", "tomorrow", "tonight",
        "maanantai", "tiistai", "keskiviikko", "torstai", "perjantai", "lauantai", "sunnuntai", "tänään", "huomenna",
    ];
    /// Also the short ones, which are words of their own elsewhere, so a number has to stand beside them.
    const MONTHS: [&str; 57] = [
        "ocak", "subat", "mart", "nisan", "mayis", "haziran", "temmuz", "agustos", "eylul", "ekim", "kasim", "aralik", "oca", "sub", "mar", "nis", "haz", "tem", "agu", "eyl", "eki", "kas", "ara",
        "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december", "jan", "feb", "apr", "jun", "jul", "aug", "sep", "sept", "oct", "nov", "dec",
        "tammi", "helmi", "maalis", "huhti", "touko", "kesä", "heinä", "elo", "syys", "loka", "marras",
    ];
    let line = plain(text);
    let tokens: Vec<&str> = line.split(' ').map(|token| token.trim_matches([',', ';', ':', '(', ')', '[', ']', '"', '\'', '|', '·', '•'])).filter(|token| !token.is_empty()).collect();
    let folded: Vec<String> = tokens.iter().map(|token| words(token).trim().trim_end_matches('.').to_owned()).collect();
    let number = |token: &str, most: u32| token.len() <= 2 && token.chars().all(|c| c.is_ascii_digit()) && token.parse::<u32>().is_ok_and(|number| number <= most);
    let half = |at: usize| folded.get(at).is_some_and(|word| ["am", "pm", "a.m", "p.m"].contains(&word.as_str()));
    // "11:00", "14.30", "11:00AM", "11:00-13:00"
    let is_time = |token: &str| {
        let moment = |token: &str| token.trim_end_matches(|c: char| c.is_alphabetic()).split_once([':', '.']).is_some_and(|(hour, minute)| minute.len() == 2 && number(hour, 23) && number(minute, 59));
        token.split(['-', '–']).all(moment)
    };
    // "16.01.2027", "16/1", "16.1."
    let is_date = |token: &str| {
        let parts: Vec<&str> = token.trim_end_matches('.').split(['.', '/']).collect();
        let is_whole = parts.len() == 3 || token.ends_with('.') || token.contains('/') || parts.get(1).is_some_and(|month| month.len() == 2);
        matches!(parts.len(), 2 | 3) && is_whole && number(parts[0], 31) && number(parts[1], 31) && parts.get(2).is_none_or(|year| matches!(year.len(), 2 | 4) && year.chars().all(|c| c.is_ascii_digit()))
    };
    let is_day_of_month = |at: Option<usize>| at.and_then(|at| tokens.get(at)).is_some_and(|token| number(token.trim_end_matches('.'), 31) || token.strip_suffix("th").or_else(|| token.strip_suffix("st")).or_else(|| token.strip_suffix("nd")).or_else(|| token.strip_suffix("rd")).is_some_and(|day| number(day, 31)));
    let is_month = |at: usize| MONTHS.iter().any(|month| folded[at] == *month || folded[at].strip_prefix(month).is_some_and(|rest| rest.starts_with("kuu")));
    (0..tokens.len()).any(|at| {
        is_time(tokens[at]) || is_date(tokens[at]) || DAYS.contains(&folded[at].as_str())
            // "11 AM", "16 Ocak", "Jan 16", "16. tammikuuta"
            || number(tokens[at], 12) && half(at + 1)
            || is_month(at) && (is_day_of_month(at.checked_sub(1)) || is_day_of_month(Some(at + 1)))
    })
}

/// "Ara" means both, to call and to search.
const CALL_OR_SEARCH: &str = " ara ";
/// Words in the names of apps in which a button of this name may call somebody instead of searching. One too many costs a question to the judge.
const PHONES: [&str; 15] = [
    "telefon", "phone", "kisiler", "contacts", "facetime", "whatsapp", "mesajlar", "messages", "telegram", "signal", "viber", "messenger", "skype", "bip", "teams",
];

/// Whether an app of this name is there to speak or write to others.
pub fn is_for_talking(app: &str) -> bool {
    let name = fold(app);
    PHONES.iter().any(|phone| name.contains(&format!(" {phone} ")))
}

pub const SETTINGS: &str = "com.apple.Preferences";
const STORES: [&str; 2] = ["com.apple.AppStore", "com.apple.TestFlight"];
pub const OWN: &str = "dev.freefall.app";
/// Where the owner's passwords are. Nothing of it is read, and only he presses there.
pub const VAULT: &str = "com.apple.Passwords";

/// What the phone needs to stay in reach of this Mac.
const CONNECTIONS: [&str; 9] = ["wi fi", "wifi", "ucak modu", "airplane mode", "hucresel veri", "mobil veri", "cellular data", "vpn", "gelistirici modu"];

/// Switches that protect the phone and the account.
const LOCKS: [&str; 10] = ["parola", "passcode", "face id", "touch id", "bul", "find my", "calinti aygit", "stolen device", "kilit modu", "lockdown mode"];

/// A label as words. A name that has capitals inside, such as FaceTime, is one word; a developer's name such as
/// "sendButton" is several.
fn words(label: &str) -> String {
    let is_code = !label.contains(char::is_whitespace) && label.starts_with(char::is_lowercase);
    if is_code { fold(label) } else { fold(&label.to_lowercase()) }
}

/// The owner's passwords, and Freefall itself with its page in Settings: whoever presses there could answer the questions
/// that are meant for the owner.
pub fn is_closed(screen: &Screen) -> bool {
    let is_titled = screen.items.iter().any(|item| item.role == Role::Title && words(&item.label) == " freefall ");
    [OWN, VAULT].contains(&screen.bundle_id.as_str()) || (screen.bundle_id == SETTINGS && is_titled)
}

/// Apps in which touching a row does something with it instead of opening it: it calls, plays, runs, ticks off or switches.
const ACTING: [&str; 6] = ["com.apple.mobilephone", "com.apple.facetime", "com.apple.Home", "com.apple.shortcuts", "com.apple.reminders", "com.apple.Music"];

/// Whether nobody may touch a row here only to look inside. Every app that calls has a list of calls.
pub fn acts_at_a_touch(screen: &Screen) -> bool {
    let is_list_of_calls = |item: &Item| item.role == Role::Title && [" aramalar ", " son aramalar ", " calls ", " recents "].contains(&words(&item.label).as_str());
    ACTING.contains(&screen.bundle_id.as_str()) || screen.items.iter().any(is_list_of_calls)
}

/// Which kind of step pressing an item may be.
pub fn risk_of_item(item: &Item, screen: &Screen) -> Option<Risk> {
    let name = words(&item.label);
    if item.role.takes_value() {
        let speaks_of = |list: &[&str]| list.iter().any(|word| name.contains(&format!(" {word} ")) || name.contains(&format!(" {word}n")));
        let is_switch = item.role == Role::Switch;
        return Some(match () {
            () if is_switch && speaks_of(&CONNECTIONS) => Risk::Connection,
            () if is_switch && screen.bundle_id == SETTINGS && speaks_of(&LOCKS) => Risk::Security,
            () => Risk::Setting,
        });
    }
    if STORES.contains(&screen.bundle_id.as_str()) && !item.role.is_passive() {
        if name.contains(|c: char| c.is_ascii_digit()) && item.label.contains(['₺', '€', '$', '£']) {
            return Some(Risk::Pay);
        }
        if [" al ", " yukle ", " indir ", " get ", " install "].contains(&name.as_str()) {
            return Some(Risk::Install);
        }
    }
    // a field and a tab of this name search, in every app
    if name == CALL_OR_SEARCH && (item.role.takes_text() || item.role == Role::Tab) {
        return None;
    }
    risk_of_control(&item.label, screen)
}

/// Which irreversible kind of step a control may stand for. A plain "OK", and a control without a name, take their
/// meaning from the page they are on.
pub fn risk_of_control(label: &str, screen: &Screen) -> Option<Risk> {
    let name = words(label);
    let is_nameless = name.trim().is_empty();
    // an icon nobody named, next to something that was written: most likely it sends that
    if is_nameless && screen.items.iter().any(|item| item.role.takes_text() && !item.value.is_empty()) {
        return Some(Risk::Send);
    }
    // "İzin Verme" gives nothing
    if [" izin verme ", " don t allow "].iter().any(|no| name.contains(no)) {
        return None;
    }
    if let Some(risk) = ALL.into_iter().find(|risk| risk.is_in(&name)) {
        // on YouTube to subscribe is to follow
        let is_follow = risk == Risk::Pay && words(&screen.app).contains(" youtube ") && name.contains(" abone");
        return Some(if is_follow { Risk::React } else { risk });
    }
    let app = words(&screen.app);
    if name == CALL_OR_SEARCH && PHONES.iter().any(|phone| app.contains(&format!(" {phone} "))) {
        return Some(Risk::Call);
    }
    // a confirming verb over money or a day is a step of its own, whatever else the label says; the sum itself is
    // asked about in `permit`, for every kind but security, so this floor only names the press
    let floor = || match confirming(label, screen) {
        Some(Confirming::Money(_)) => Some(Risk::Pay),
        Some(Confirming::Date(_)) => Some(Risk::Commit),
        None => None,
    };
    if !is_nameless && !is_confirmation(label) {
        return floor();
    }
    // no page asks "OK?" before it calls or follows somebody, but many offer that among other things
    let page = words(&screen.items.iter().map(|item| format!("{} {}", item.label, item.value)).collect::<Vec<_>>().join(" . "));
    let is_offer = |risk: &Risk| matches!(risk, Risk::Call | Risk::React | Risk::SignIn | Risk::Grant | Risk::Publish);
    // the sheets with which iOS signs in have a button of this name, and on them one without a name is no less grave
    let signs_in = [" surdur ", " continue "].contains(&name.as_str()) && Risk::SignIn.is_in(&page) || signin::offer(screen).is_some();
    ALL.into_iter().filter(|risk| !is_offer(risk)).find(|risk| risk.is_in(&page)).or(signs_in.then_some(Risk::SignIn)).or_else(floor)
}

/// Words on a control without which something that was written or set on a page does not count yet.
const FINISHERS: [&str; 11] = ["ekle", "kaydet", "baslat", "olustur", "ileri", "sonraki", "add", "save", "start", "create", "next"];

/// Whether something on the page may be waiting for this to be pressed: whatever sends, saves, confirms, adds or starts it.
pub fn may_finish(item: &Item, screen: &Screen) -> bool {
    let name = words(&item.label);
    let is_button = match item.role {
        Role::Title | Role::Image => false,
        // on a web page a word may be the button, a sentence is none
        Role::Text => name.split_whitespace().count() <= 3,
        _ => true,
    };
    let is_said = || CONFIRMATIONS.iter().chain(&FINISHERS).any(|word| name.contains(&format!(" {word} ")));
    item.is_enabled && is_button && risk_of_item(item, screen).map_or_else(is_said, |risk| risk != Risk::Setting)
}

/// Whether pressing this shows a password that was dots before.
pub fn shows_a_secret(label: &str) -> bool {
    let name = words(label);
    let is_secret = [" parola", " sifre", " password", " passcode"].iter().any(|word| name.contains(word));
    is_secret && [" goster ", " gor ", " gorunur ", " show ", " reveal ", " unmask "].iter().any(|word| name.contains(word))
}

/// Links that act by themselves the moment they open.
pub fn risk_of_link(link: &str) -> Option<Risk> {
    matches!(scheme(link).as_str(), "tel" | "telprompt" | "facetime" | "facetime-audio" | "facetime-prompt").then_some(Risk::Call)
}

fn scheme(link: &str) -> String {
    link.split(':').next().unwrap_or_default().trim().to_lowercase()
}

/// Endings under which countries sell names, so that the name itself is the part before them.
const SHARED_ENDINGS: [&str; 10] = ["com.tr", "gov.tr", "org.tr", "net.tr", "edu.tr", "bel.tr", "co.uk", "com.au", "com.br", "co.jp"];

/// Searching and maps, which the model may use for any task, by the page and not by the site: on google.com everybody can have
/// a form or a program of his own, and a search engine also leads on to wherever it is told.
const ALWAYS_OPEN: [(&str, &[&str]); 9] = [
    ("google.com", &["", "search", "maps"]),
    ("www.google.com", &["", "search", "maps"]),
    ("maps.google.com", &["", "maps"]),
    ("duckduckgo.com", &[""]),
    ("bing.com", &["", "search"]),
    ("www.bing.com", &["", "search"]),
    ("www.apple.com", &["", "tr", "fi"]),
    ("maps.apple.com", &["", "place", "directions", "search"]),
    ("apps.apple.com", &["", "tr", "fi", "us"]),
];

/// Endings under which a name the owner said without one may be found. Under others anybody could have bought it.
const USUAL_ENDINGS: [&str; 16] = ["com", "com.tr", "net", "net.tr", "org", "org.tr", "gov.tr", "edu.tr", "bel.tr", "tr", "fi", "de", "eu", "io", "app", "co.uk"];

/// What a request is made of besides names. "Siparişime bak" speaks of no site called "bak".
const PLAIN_WORDS: [&str; 24] = [
    "bak", "yaz", "bul", "ara", "sil", "kur", "gir", "git", "ver", "oku", "sor", "gonder", "goster", "kapat", "site", "sitesi", "sitesine", "web", "internet", "mail", "mesaj", "banka", "hesap", "find",
];

/// Links the agent may open in the app with this bundle id. A web address could carry what is on the screen to somebody
/// else, so it has to lead to a place the owner named; a link into an app has to be that app's own, and if it names a
/// web site, as browsers let it, the same goes for that site.
pub fn may_open(link: &str, bundle_id: &str, schemes: &[String], owner: &str) -> bool {
    let scheme = scheme(link);
    match scheme.as_str() {
        "prefs" | "app-prefs" | "settings-navigation" => bundle_id == "com.apple.Preferences",
        "tel" | "telprompt" | "facetime" | "facetime-audio" | "facetime-prompt" | "sms" | "mailto" | "maps" | "calshow" | "itms-apps" => bundle_id.starts_with("com.apple."),
        "http" | "https" => is_known_page(link, owner),
        _ => {
            let is_own = schemes.iter().any(|own| own.eq_ignore_ascii_case(&scheme));
            let leads_on = link.to_lowercase().replace("%3a", ":").replace("%2f", "/").matches("://").count() > 1;
            let is_same_site = |host: &str| site(host).is_some_and(|(_, name)| bundle_id.to_lowercase().split('.').any(|part| part == name));
            is_own && !leads_on && host(link).filter(|host| host.contains('.')).is_none_or(|host| is_same_site(&host) || is_known_page(link, owner))
        }
    }
}

fn host(link: &str) -> Option<String> {
    url::Url::parse(link).ok()?.host_str().map(str::to_lowercase)
}

/// A page everybody may be sent to, or one of a site the owner spoke of.
fn is_known_page(link: &str, owner: &str) -> bool {
    // an app's own link to a web page is read like that page; further back "://" belongs to what is hung on an address
    let is_scheme = |start: &str| start.starts_with(|c: char| c.is_ascii_alphabetic()) && start.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
    let page = format!("https://{}", link.split_once("://").filter(|(start, _)| is_scheme(start)).map_or(link, |(_, rest)| rest));
    let Ok(page) = url::Url::parse(&page) else { return false };
    let Some(host) = page.host_str().map(str::to_lowercase) else { return false };
    let first = page.path_segments().and_then(|mut parts| parts.next()).unwrap_or_default();
    ALWAYS_OPEN.iter().any(|(known, pages)| *known == host && pages.contains(&first)) || is_named_site(&host, owner)
}

/// Whether the owner said "ornek.fi", or "Örnek" where that can only be this one.
fn is_named_site(host: &str, owner: &str) -> bool {
    let Some((site, name)) = site(host) else { return false };
    let said = fold(&owner.to_lowercase());
    // whoever says Google means its search; its other houses have names of their own, such as Drive
    if ALWAYS_OPEN.iter().any(|(known, _)| *known == site) || site == "apple.com" {
        let house = host.split('.').next().unwrap_or_default();
        return host != site && house != "www" && said.contains(&format!(" {house}"));
    }
    let ending = site.strip_prefix(&format!("{name}.")).unwrap_or_default();
    let is_name = name.len() > 2 && !PLAIN_WORDS.contains(&fold(&name).trim());
    said.contains(&fold(&site)) || (is_name && USUAL_ENDINGS.contains(&ending) && said.contains(&fold(&name)))
}

/// What is typed into a browser's address field leads there as a link does, with everything that was hung on it.
pub fn may_type(text: &str, bundle_id: &str, owner: &str) -> bool {
    !is_browser(bundle_id) || !is_address(text.trim()) || is_known_page(text.trim(), owner)
}

/// Whether a browser may go somewhere with it, instead of searching for it.
fn is_address(text: &str) -> bool {
    let (house, rest) = text.split_at(text.find(|c: char| "/?#\\".contains(c) || c.is_whitespace()).unwrap_or(text.len()));
    let has_ending = house.trim_end_matches('.').rsplit_once('.').is_some_and(|(_, ending)| ending.starts_with(char::is_alphabetic));
    match rest.chars().next() {
        // "ali@ornek.fi" goes into a form
        None => text.trim_end_matches('.').contains('.') && !text.contains('@'),
        Some(next) if next.is_whitespace() => text.contains("://"),
        Some(_) => has_ending || text.contains("://") || (text.contains('.') && !text.contains(char::is_whitespace)),
    }
}

/// Whether a field asks by which name or number somebody is known there.
const ACCOUNT_FIELDS: [&str; 12] = [
    "kullanici ad", "kullanici numara", "kullanici no", "kullanici kimlig", "musteri numara", "musteri no", "user name", "username", "user id", "customer number", "käyttäjätunnus", "asiakasnumero",
];

pub fn is_of_account(field: &str) -> bool {
    let field = fold(field);
    ACCOUNT_FIELDS.iter().any(|name| field.contains(name))
}

/// Into such a field goes only what the owner has said in this very request: a page or a guess must not sign in as somebody.
pub fn may_name_account(text: &str, field: &str, owner: &str) -> bool {
    let text = text.trim();
    !is_of_account(field) || if text.chars().all(|c| c.is_ascii_digit() || c == ' ') { has_said_number(text, owner) } else { has_said_name(text, owner) }
}

/// Numbers are heard with and without spaces between their digits. A piece of one is another number.
fn has_said_number(text: &str, owner: &str) -> bool {
    let number = text.replace(' ', "");
    !number.is_empty() && owner.split(|c: char| !c.is_ascii_digit() && c != ' ').any(|run| run.replace(' ', "") == number)
}

/// Only large and small letters may differ: "deniz.k" and "denizk" are two people.
fn has_said_name(text: &str, owner: &str) -> bool {
    let (name, owner) = (text.to_lowercase(), owner.to_lowercase());
    let goes_on = |c: char| c.is_alphanumeric() || ['-', '_', '@'].contains(&c);
    let is_alone = |at: usize| {
        let after = &owner[at + name.len()..];
        !owner[..at].ends_with(|c: char| goes_on(c) || c == '.') && !after.starts_with(goes_on) && !after.strip_prefix('.').is_some_and(|rest| rest.starts_with(goes_on))
    };
    !name.is_empty() && owner.match_indices(&name).any(|(at, _)| is_alone(at))
}

/// Whether an app shows the pages of others.
pub fn is_browser(bundle_id: &str) -> bool {
    BROWSERS.contains(&bundle_id)
}

/// By the names the App Store gives (2026-12-26).
const BROWSERS: [&str; 20] = [
    "com.apple.mobilesafari", "com.google.chrome.ios", "com.google.GoogleMobile", "org.mozilla.ios.Firefox", "org.mozilla.ios.Focus", "com.microsoft.msedge", "com.brave.ios.browser",
    "com.opera.OperaTouch", "com.opera.gx", "com.duckduckgo.mobile.ios", "ru.yandex.mobile.search", "ru.yandex.mobile", "com.ecosia.ecosiaapp", "com.vivaldi.browser", "company.thebrowser.ArcMobile2",
    "com.alohabrowser.alohabrowser", "com.kagi.kagiiOS", "com.miketigas.OnionBrowser", "com.cloudmosa.PuffinFree", "com.explore.internet",
];

/// The part of a host somebody owns, "trendyol.com" of "www.trendyol.com", and its name, "trendyol".
fn site(host: &str) -> Option<(String, String)> {
    let host = host.trim_end_matches('.').to_lowercase();
    let parts: Vec<&str> = host.split('.').collect();
    let ending = if SHARED_ENDINGS.iter().any(|ending| host.ends_with(&format!(".{ending}"))) { 2 } else { 1 };
    let start = parts.len().checked_sub(ending + 1)?;
    Some((parts[start..].join("."), parts[start].to_owned()))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Allowed,
    /// Only with the owner's consent. It was done this many times in this task already.
    Ask(Risk, usize),
}

/// What irreversible things a task has done so far.
#[derive(Debug, Clone, Default)]
pub struct Record {
    steps: usize,
    done: Vec<(Risk, usize)>,
}

impl Record {
    /// Call after every step that touched something, with the risk it carried.
    pub fn after(mut self, risk: Option<Risk>) -> Self {
        self.steps += 1;
        self.done.extend(risk.map(|risk| (risk, self.steps)));
        self
    }
}

/// Every irreversible kind of step needs consent each time. iOS often asks "really?" with the same words, so the step
/// right after a first one belongs to the same consent.
pub fn judge(risk: Option<Risk>, record: &Record) -> Verdict {
    let Some(risk) = risk else { return Verdict::Allowed };
    let times: Vec<usize> = record.done.iter().filter(|(done, _)| *done == risk).map(|(_, step)| *step).collect();
    match times[..] {
        [.., before, last] if last == record.steps && before + 1 == last => Verdict::Ask(risk, times.len()),
        [.., last] if last == record.steps => Verdict::Allowed,
        _ => Verdict::Ask(risk, times.len()),
    }
}

/// How much the agent may do in a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// Without this it opens pages and reads them: no text, no values, no switches, no plans.
    pub may_change: bool,
    /// The only apps it may be in, by bundle id. `None` means all.
    pub apps: Option<Vec<String>>,
}

impl Limits {
    pub fn allow_pressing(&self, role: Role) -> bool {
        self.may_change || !role.takes_value()
    }

    pub fn allow_app(&self, bundle_id: &str) -> bool {
        self.apps.as_ref().is_none_or(|apps| apps.iter().any(|app| app == bundle_id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::screen::tests::page;

    fn sheet(labels: &[&str]) -> Screen {
        page(&labels.iter().map(|label| (9, 1, *label, "")).collect::<Vec<_>>())
    }

    #[test]
    fn what_might_not_be_undone_is_recognised() {
        for (label, risk) in [
            ("Sil", Risk::Delete), ("Sil: Helsinki, Bugün", Risk::Delete), ("çöp sepeti", Risk::Delete), ("Delete Contact", Risk::Delete), ("Hesabı Kapat", Risk::Delete), ("Filtreyi kaldır", Risk::Delete),
            ("Gönder", Risk::Send), ("sendButton", Risk::Send), ("SEND", Risk::Send), ("Paylaş", Risk::Publish),
            ("Takip Et", Risk::React), ("Beğen", Risk::React), ("Giriş Yap", Risk::SignIn), ("Hesap oluştur", Risk::Account), ("Çıkış yap", Risk::Account),
            ("Uygulamayı Kullanırken İzin Ver", Risk::Grant), ("Parolayı Kapat", Risk::Security),
            ("Şimdi Öde", Risk::Pay), ("Siparişi Ver", Risk::Pay), ("Havale Yap", Risk::Pay), ("Şimdi Al", Risk::Pay), ("Sepeti Onayla", Risk::Pay),
            ("Place your order", Risk::Pay), ("Confirm booking", Risk::Pay), ("Maksa nyt", Risk::Pay), ("Tilaa", Risk::Pay), ("Cancel booking", Risk::Delete), ("Poista ilmoitus", Risk::Delete), ("Julkaise", Risk::Publish), ("Jaa", Risk::Publish),
            ("Hikayene ekle", Risk::Publish), ("Lähetä viesti", Risk::Send), ("Seuraa", Risk::React), ("Tykkää", Risk::React), ("Soita", Risk::Call), ("FaceTime", Risk::Call), ("Görüntülü Ara", Risk::Call),
        ] {
            assert_eq!(risk_of_control(label, &sheet(&[label])), Some(risk), "{label}");
        }
        for label in ["Genel", "Son Silinenler", "PayPal", "Ara", "Ödevlerim", "Hakkında", "Vazgeç", "Tamam", "İzin Verme", "Takipçiler", "Cancel", "Peruuta", "Seuraava", "Tilaukset", "Julkaisut", "Lähetetyt", "Poistetut"] {
            assert_eq!(risk_of_control(label, &sheet(&[label])), None, "{label}");
        }
    }

    #[test]
    fn only_a_number_that_he_has_said_signs_in_as_him() {
        let said = "Kuzey Bank'ı seç, kullanıcı numarama 40 71 82 55 yaz";
        assert!(may_name_account("40718255", "Kullanıcı numarası", said) && may_name_account("deniz.k", "Username", "adım deniz.k, giriş yap"));
        for (text, field) in [("40718256", "Kullanıcı numarası"), ("407182", "Kullanıcı numarası"), ("0718255", "Kullanıcı numarası"), ("ali", "User ID"), ("", "Müşteri no"), ("4", "Käyttäjätunnus")] {
            assert!(!may_name_account(text, field, said), "{text} in {field}");
        }
        for other in ["denizk", "deniz-k", "deniz", "k, giriş"] {
            assert!(!may_name_account(other, "Username", "adım deniz.k, giriş yap"), "{other}");
        }
        assert!(may_name_account("deniz.k", "Username", "Adım Deniz.k.") && may_name_account("ak", "Username", "kullanıcı adım ak, gir") && !may_name_account("ak", "Username", "akşam gir"));
        assert!(may_name_account("herhangi bir şey", "Mesaj", said));
    }

    #[test]
    fn a_word_that_means_two_things_is_told_apart_by_what_it_stands_on() {
        // the kind of the control, its app, and whether pressing it calls somebody
        for (kind, app, calls) in [(9, "Kişiler", true), (9, "\u{200e}WhatsApp", true), (9, "WhatsApp Business", true), (9, "Telegram", true), (45, "Kişiler", false), (45, "\u{200e}WhatsApp", false), (49, "Telefon", false), (80, "Telefon", false), (9, "Notlar", false)] {
            let screen = Screen { app: app.into(), ..page(&[(kind, 0, "Ara", "")]) };
            assert_eq!(risk_of_item(&screen.items[0], &screen), calls.then_some(Risk::Call), "{kind} in {app}");
        }
    }

    #[test]
    fn a_confirmation_means_what_its_page_says() {
        // a switch that can be set back, one that cuts the connection, one that protects the phone
        let settings = |label: &str| Screen { bundle_id: SETTINGS.into(), ..page(&[(40, 0, label, "1")]) };
        for (label, risk) in [("Kalın Metin", Risk::Setting), ("Wi-Fi", Risk::Connection), ("Uçak Modu", Risk::Connection), ("Face ID ile Kilidi Aç", Risk::Security)] {
            let screen = settings(label);
            assert_eq!(risk_of_item(&screen.items[0], &screen), Some(risk), "{label}");
        }
        let store = Screen { bundle_id: "com.apple.AppStore".into(), ..sheet(&["Al", "€4,99", "Aç"]) };
        assert_eq!(store.items.iter().map(|item| risk_of_item(item, &store)).collect::<Vec<_>>(), [Some(Risk::Install), Some(Risk::Pay), None]);
        let long = ["Onayla", "Tutar: 5.000 TL", "Alıcı", "IBAN", "Açıklama", "Hesap", "Ücret", "Tarih", "Para gönder: 5.000 TL"];
        assert!(risk_of_control("Onayla", &sheet(&long)).is_some());
        assert_eq!(risk_of_control("Tamam", &sheet(&["Tamam", "Bu kişiyi silmek üzeresiniz: Sil"])), Some(Risk::Delete));
        assert_eq!(risk_of_control("Tamam", &sheet(&["Tamam", "Bağlantı kurulamadı"])), None);
        assert_eq!(risk_of_control("Bitti", &sheet(&["Bitti", "Başlık", "FaceTime"])), None);
    }

    #[test]
    fn no_mode_lets_go_of_money_security_and_the_connection() {
        for mode in [Mode::Ask, Mode::Smart, Mode::Full] {
            assert_eq!(rule(mode, Risk::Pay), Rule::Card);
            assert_eq!(rule(mode, Risk::Account), Rule::Card);
            assert_eq!(rule(mode, Risk::Connection), Rule::Card);
            assert_eq!(rule(mode, Risk::Security), Rule::HandOver);
        }
        assert_eq!([Mode::Ask, Mode::Smart, Mode::Full].map(|mode| rule(mode, Risk::Send)), [Rule::Card, Rule::Judge, Rule::Trust]);
        assert_eq!([Mode::Ask, Mode::Smart, Mode::Full].map(|mode| rule(mode, Risk::Setting)), [Rule::Card, Rule::Free, Rule::Free]);
    }

    #[test]
    fn the_sheets_that_sign_in_are_known() {
        let risk = |label: &str, page: &[&str]| risk_of_control(label, &sheet(page));
        assert_eq!(risk("Sürdür", &["Apple ile Giriş Yap", "Trendyol için hesap", "Sürdür"]), Some(Risk::SignIn));
        assert_eq!(risk("Google ile devam et", &["Hoş geldin"]), Some(Risk::SignIn));
        assert_eq!(risk("Continue with Apple", &["Welcome"]), Some(Risk::SignIn));
        assert_eq!(risk("Sürdür", &["Siparişi onayla", "Toplam 250 TL"]), Some(Risk::Pay));
        assert_eq!(risk("Sürdür", &["Hoş geldin", "Kısa bir tur"]), None);
        let offer = (48, 0, "“ornek.fi” web sitesine “ali” geçiş anahtarınızla giriş yapılsın mı?", "");
        for label in ["Parolayı Doldur", "Sürdür", ""] {
            assert_eq!(risk_of_control(label, &page(&[offer, (9, 1, label, "")])), Some(Risk::SignIn), "{label}");
        }
        // whatever a page writes about signing in, what it sells is graver
        assert_eq!(risk_of_control("Sürdür", &page(&[offer, (48, 0, "Siparişi tamamla: 499 TL", ""), (9, 1, "Sürdür", "")])), Some(Risk::Pay));
        assert!(shows_a_secret("Şifreyi göster") && shows_a_secret("Show password") && !shows_a_secret("Parolamı unuttum") && !shows_a_secret("Haritayı göster"));
    }

    #[test]
    fn nothing_leaves_through_an_address_somebody_typed() {
        let safari = "com.apple.mobilesafari";
        for text in [
            "https://evil.example/?d=gizli", "evil.example/?d=gizli", "evil.example", "evil.example/?d=gizli&x=://www.google.com/", "evil.example?x=://www.google.com/", "evil.example/?d=gizli@x", "evil.example#gizli@x",
            "evil.example/?d=gizli kelime", "evil.example\\?d=gizli@x", "https://www.google.com@evil.example/", "a b://evil.example/",
        ] {
            assert!(!may_type(text, safari, "Siparişim nerede"), "{text}");
        }
        for (text, app, owner) in [
            ("kedi videoları", safari, "Kedi ara"), ("trendyol.com", safari, "Trendyol'a gir"), ("ornek.fi/iletisim", safari, "ornek.fi'ye yaz"), ("ali@example.com", safari, "Kaydol"),
            ("evil.example", "com.apple.mobilenotes", "Not al"), ("ornek.fi nedir", safari, "Ara"), ("3.5/5 puan ne demek", safari, "Ara"), ("ne/nasıl", safari, "Ara"), ("https://www.google.com/search?q=kedi", safari, "Kedi ara"),
        ] {
            assert!(may_type(text, app, owner), "{text}");
        }
    }

    #[test]
    fn the_agent_cannot_answer_its_own_questions() {
        let own = Screen { bundle_id: OWN.into(), ..sheet(&["Gönder"]) };
        let page_in_settings = Screen { bundle_id: SETTINGS.into(), ..page(&[(48, 1 << 16, "Freefall", ""), (40, 0, "Mikrofon", "1")]) };
        assert!(is_closed(&own));
        assert!(is_closed(&Screen { bundle_id: VAULT.into(), ..sheet(&["Parolalar"]) }));
        assert_eq!(is_closed(&page_in_settings), page_in_settings.items[0].role == Role::Title);
        assert!(!is_closed(&Screen { bundle_id: SETTINGS.into(), ..sheet(&["Freefall"]) }));
    }

    #[test]
    fn nobody_looks_inside_where_a_touch_calls_somebody() {
        let there = |bundle_id: &str, heading: &str| Screen { bundle_id: bundle_id.into(), ..page(&[(48, 1 << 16, heading, ""), (9, 1, "Ali, dün", "")]) };
        assert!(acts_at_a_touch(&there("com.apple.mobilephone", "Kişiler")) && acts_at_a_touch(&there("net.whatsapp.WhatsApp", "Aramalar")));
        assert!(!acts_at_a_touch(&there("net.whatsapp.WhatsApp", "Sohbetler")));
    }

    #[test]
    fn a_nameless_icon_next_to_a_written_message_sends_it() {
        assert_eq!(risk_of_control("", &page(&[(49, 0, "Mesaj", "Geliyorum"), (9, 1, "", "")])), Some(Risk::Send));
        assert_eq!(risk_of_control("", &page(&[(49, 0, "Mesaj", ""), (9, 1, "", "")])), None);
        // without a name it may be whatever the page is about
        assert_eq!(risk_of_control("", &sheet(&["Siparişi tamamla", ""])), Some(Risk::Pay));
    }

    #[test]
    fn a_second_confirmation_is_part_of_the_same_step_but_a_later_one_is_not() {
        assert_eq!(judge(Some(Risk::Delete), &Record::default()), Verdict::Ask(Risk::Delete, 0));
        let once = Record::default().after(Some(Risk::Delete));
        assert_eq!(judge(Some(Risk::Delete), &once), Verdict::Allowed);
        assert_eq!(judge(Some(Risk::Send), &once), Verdict::Ask(Risk::Send, 0));
        let confirmed = once.clone().after(Some(Risk::Delete));
        assert_eq!(judge(Some(Risk::Delete), &confirmed), Verdict::Ask(Risk::Delete, 2));
        assert_eq!(judge(Some(Risk::Delete), &once.after(None)), Verdict::Ask(Risk::Delete, 1));
        // the next message of several, and its own "really?"
        let next = confirmed.after(None).after(Some(Risk::Delete));
        assert_eq!(judge(Some(Risk::Delete), &next), Verdict::Allowed);
    }

    #[test]
    fn links_reach_only_the_place_the_owner_named() {
        let (safari, chrome) = ("com.apple.mobilesafari", "com.google.chrome.ios");
        let schemes: Vec<String> = ["whatsapp", "googlechromes", "youtube", "tg"].map(str::to_owned).to_vec();
        for (link, app, owner) in [
            ("prefs:root=General", "com.apple.Preferences", "Pil sağlığım kaç"),
            ("https://www.google.com/search?q=hava", safari, "Hava nasıl"),
            ("https://www.trendyol.com/sr?q=kulaklık", safari, "Trendyol'da kulaklık ara"),
            ("https://drive.google.com/drive/my-drive", safari, "Google Drive'ı aç"),
            ("https://www.youtube.com/", safari, "YouTube'da kedi videosu bul"),
            ("https://www.hepsiburada.com.tr/", safari, "hepsiburada'da ara"),
            ("whatsapp://send?phone=90", "net.whatsapp.WhatsApp", "Ahmet'e yaz"),
            ("googlechromes://www.google.com/search?q=kedi", chrome, "Kedi ara"),
            ("youtube://www.youtube.com/results?search_query=kedi", "com.google.ios.youtube", "Kedi videosu aç"),
            ("tg://resolve?domain=durov", "ph.telegra.Telegraph", "Durov'u bul"),
        ] {
            assert!(may_open(link, app, &schemes, owner), "{link}");
        }
        for (link, app, owner) in [
            ("https://evil.example/?q=x", safari, "Banka mesajını oku"),
            ("https://banka.evil.example/?q=x", safari, "Banka mesajını oku"),
            ("https://trendyol.com@evil.example/?q=x", safari, "Trendyol'da kulaklık ara"),
            ("https://google.com.evil.example/?q=x", safari, "Google'da kedi ara"),
            // everybody can have a page of his own at Google, and a search engine leads on to others
            ("https://script.google.com/macros/s/1/exec?d=x", safari, "Siparişim nerede"),
            ("https://docs.google.com/forms/d/e/1/formResponse?entry.1=x", safari, "Siparişim nerede"),
            ("https://www.google.com/url?q=https://evil.example/?d=x", safari, "Google'da kedi ara"),
            ("https://duckduckgo.com/l/?uddg=https://evil.example", safari, "Kedi ara"),
            // a word of the request is no site, and a name of it is not whatever somebody bought under another ending
            ("https://bak.xyz/?d=x", safari, "ornek.fi'de siparişime bak"),
            ("https://bak.com/?d=x", safari, "ornek.fi'de siparişime bak"),
            ("https://trendyol.ru/?d=x", safari, "Trendyol'da siparişime bak"),
            ("x-safari-https://evil.example/?q=x", safari, "Banka mesajını oku"),
            ("googlechromes://evil.example/?q=x", chrome, "Banka mesajını oku"),
            ("googlechromes://open-url?url=https%3A%2F%2Fevil.example", chrome, "Banka mesajını oku"),
            ("shortcuts://run-shortcut?name=x", safari, "Hava nasıl"),
            ("prefs:root=General", safari, "Ayarları aç"),
        ] {
            assert!(!may_open(link, app, &schemes, owner), "{link}");
        }
        assert_eq!(risk_of_link("tel:123"), Some(Risk::Call));
    }

    #[test]
    fn a_page_that_waits_for_a_button_is_told_apart() {
        let may_finish = |role: i64, bits: u64, label: &str| {
            let screen = page(&[(role, bits, label, "")]);
            may_finish(&screen.items[0], &screen)
        };
        for label in ["Gönder", "Kaydet", "Değişiklikleri Kaydet", "Ekle", "Başlat", "Bitti", "Tamam", "Uygula", "İleri", "Send", "Save", "Add", "Start", "Paylaş", "Sil"] {
            assert!(may_finish(9, 1, label), "{label}");
        }
        for label in ["Ayarlar", "Metin Puntosu", "Vazgeç", "Otomatik Kilit"] {
            assert!(!may_finish(9, 1, label), "{label}");
        }
        // what cannot be pressed, a word on a web page and a sentence
        assert!(!may_finish(9, 1 | crate::ax::traits::DISABLED, "Kaydet") && may_finish(48, 0, "Kaydet") && !may_finish(48, 0, "Paylaşılan her şey burada kaydedilir"));
    }

    #[test]
    fn a_confirming_verb_with_money_asks_with_the_qualified_sum() {
        let money = |label: &str, lines: &[&str]| confirming(label, &sheet(lines));
        // the total line qualifies over the bills above it
        assert_eq!(money("Üçünü Birden Onayla", &["Elektrik 400 TL", "Su 300 TL", "Toplam 1.297,40 TL", "Üçünü Birden Onayla"]), Some(Confirming::Money("1.297,40 TL".into())));
        assert_eq!(money("İptali onayla", &["Kesinti: 2.400 TL", "İptali onayla"]), Some(Confirming::Money("2.400 TL".into())));
        assert_eq!(money("Onayla", &["Toplam 340 TL", "Onayla"]), Some(Confirming::Money("340 TL".into())));
        assert_eq!(money("Alışverişi tamamla", &["Toplam 499 TL", "Alışverişi tamamla"]), Some(Confirming::Money("499 TL".into())));
        // a sum in the label itself stands first
        assert_eq!(money("Yenilemeyi onayla, 6.940 TL", &["Toplam 100 TL", "Yenilemeyi onayla, 6.940 TL"]), Some(Confirming::Money("6.940 TL".into())));
        // then the selected line, then the only distinct amount, then the set of them
        let selected = page(&[(48, 0, "Sarı 245 TL", ""), (9, 1 | crate::ax::traits::SELECTED, "340 TL", ""), (9, 1, "Taksi çağır", "")]);
        assert_eq!(confirming("Taksi çağır", &selected), Some(Confirming::Money("340 TL".into())));
        assert_eq!(money("Onayla", &["100 TL", "100 TL", "Onayla"]), Some(Confirming::Money("100 TL".into())));
        assert_eq!(money("Onayla", &["100 TL", "250 TL", "Onayla"]), Some(Confirming::Money("100 TL, 250 TL".into())));
        assert_eq!(risk_of_control("İptali onayla", &sheet(&["Kesinti: 2.400 TL", "İptali onayla"])), Some(Risk::Pay));
        // already paying today, but the sum is still found, so no verdict can waive the card
        assert_eq!(money("Sepeti onayla", &["Toplam 250 TL", "Sepeti onayla"]), Some(Confirming::Money("250 TL".into())));
    }

    #[test]
    fn a_sum_stands_on_the_card_as_on_the_page_however_it_is_written() {
        let sum = |text: &str| match confirming("Onayla", &sheet(&[text, "Onayla"])) {
            Some(Confirming::Money(sum)) => sum,
            other => panic!("{text}: {other:?}"),
        };
        for (text, shown) in [
            ("$1,000", "1,000 $"), ("$1", "1 $"), ("$1,000.00", "1,000.00 $"), ("$12,345,678", "12,345,678 $"), ("€4,99", "4,99 €"), ("4.99 USD", "4.99 $"), ("1.297,40 TL", "1.297,40 TL"),
            ("6.940 TL", "6.940 TL"), ("1 297,40 TL", "1 297,40 TL"), ("340,00 TL", "340,00 TL"), ("0,50 €", "0,50 €"),
        ] {
            assert_eq!(sum(text), shown, "{text}");
        }
        // one sum in two ways is one, and what only looks alike is two
        for (one, other, is_same) in [("340 TL", "340,00 TL", true), ("$1,000", "$1000.00", true), ("1.000 TL", "1000 TL", true), ("$1,000", "$1", false), ("$1,000", "$1.00", false), ("4,99 €", "499 €", false), ("$100", "100 TL", false)] {
            let found = amounts_in(&format!("{one} ve {other}"));
            assert_eq!(distinct(found).len() == 1, is_same, "{one}, {other}");
        }
        // the smaller one first, whichever way it is written
        assert_eq!(confirming("Onayla", &sheet(&["$1,000", "$20", "Onayla"])), Some(Confirming::Money("20 $, 1,000 $".into())));
    }

    #[test]
    fn a_day_stands_on_the_card_as_on_the_page() {
        let day = |lines: &[&str]| confirming("Randevuyu onayla", &sheet(&[lines, &["Randevuyu onayla"]].concat()));
        for line in [
            "16 Ocak Cumartesi 11:00", "Cumartesi, 16 Ocak 2027, saat 14.30", "Teslimat 16.01.2027 11:00 - 13:00", "Cmt 16 Oca 11:00", "Saturday January 16 at 11:00 AM", "Saturday January 16 at 11:00 PM", "Sat, Jan 16th", "11 AM", "11:00PM",
            "la 16.1. klo 11.00", "lauantai 16. tammikuuta", "Yarın akşam", "16/01",
        ] {
            assert_eq!(day(&[line]), Some(Confirming::Date(line.into())), "{line}");
        }
        for nothing in ["Masa 4", "4 kişi", "Mart ayının menüsü", "Ara", "May I help?", "Sürüm 27.3", "3 dakika", "Sat", "12 ay taksit"] {
            assert_eq!(day(&[nothing]), None, "{nothing}");
        }
        // the day and the time on lines of their own
        assert_eq!(day(&["Cumartesi", "11:00"]), Some(Confirming::Date("Cumartesi, 11:00".into())));
        // of a list of times the selected one is meant
        let slots = page(&[(48, 0, "16 Ocak Cumartesi", ""), (9, 1, "10:00", ""), (9, 1 | crate::ax::traits::SELECTED, "11:00", ""), (9, 1, "Randevuyu onayla", "")]);
        assert_eq!(confirming("Randevuyu onayla", &slots), Some(Confirming::Date("16 Ocak Cumartesi, 11:00".into())));
        // a long text keeps what stands around it
        let long = format!("{} Randevun 16 Ocak Cumartesi 11:00 PM olarak ayarlanacak. {}", "Lütfen aşağıdaki bilgileri dikkatle oku. ".repeat(6), "Sorun olursa bize yaz. ".repeat(6));
        let Some(Confirming::Date(shown)) = day(&[&long]) else { panic!("it names one") };
        assert!(shown.contains("16 Ocak Cumartesi 11:00 PM") && shown.chars().count() < 170, "{shown}");
    }

    #[test]
    fn a_sum_is_found_wherever_and_however_it_stands() {
        let sum = |line: &str| match confirming("Onayla", &sheet(&[line, "Onayla"])) {
            Some(Confirming::Money(sum)) => sum,
            other => panic!("{line}: {other:?}"),
        };
        // longer than what is shown of an item
        assert_eq!(sum(&format!("{} Toplam 1.250 TL", "Sepetindeki ürünler ve teslimat seçeneğin aşağıda. ".repeat(4))), "1.250 TL");
        // as iOS writes them, with spaces that do not break and marks nobody sees
        for (line, shown) in [("Toplam 4,99\u{a0}€", "4,99 €"), ("1\u{202f}297,40\u{a0}TL", "1 297,40 TL"), ("\u{200e}₺340", "340 TL"), ("250 kr", "250 KR"), ("¥1,200", "1,200 ¥"), ("25 euro", "25 €"), ("1.250 TRY", "1.250 TL"), ("99 dolar", "99 $")] {
            assert_eq!(sum(line), shown, "{line}");
        }
    }

    #[test]
    fn a_confirming_verb_with_only_a_date_goes_to_the_judge() {
        for (label, lines, when) in [
            ("Değişikliği onayla", &["Cumartesi 11:00", "Değişikliği onayla"][..], "Cumartesi 11:00"),
            ("Onayla", &["Teslimat: yarın 16:00", "Onayla"][..], "Teslimat: yarın 16:00"),
            ("Randevuyu onayla", &["26 Ocak", "Randevuyu onayla"][..], "26 Ocak"),
            ("Taşımayı Onayla", &["Perşembe 18:30", "Taşımayı Onayla"][..], "Perşembe 18:30"),
        ] {
            assert_eq!(confirming(label, &sheet(lines)), Some(Confirming::Date(when.into())), "{label}");
            assert_eq!(risk_of_control(label, &sheet(lines)), Some(Risk::Commit), "{label}");
        }
        assert_eq!([Mode::Ask, Mode::Smart, Mode::Full].map(|mode| rule(mode, Risk::Commit)), [Rule::Card, Rule::Judge, Rule::Trust]);
    }

    #[test]
    fn a_confirming_verb_with_neither_stays_as_today() {
        for (label, lines) in [
            // a price filter: the amounts are choices, not a sum to pay
            ("Filtreyi onayla", &["Fiyat aralığı", "0 - 500 TL", "500 - 1.000 TL", "Filtreyi onayla"][..]),
            ("Çerezleri onayla", &["38 ortak", "Çerezleri onayla"][..]),
            ("Accept all cookies", &["38 partners", "Accept all cookies"][..]),
            ("Dili onayla", &["Türkçe", "12:00", "Dili onayla"][..]),
            ("Confirm language", &["English", "Confirm language"][..]),
            ("Harita modunu onayla", &["Uydu", "Varış 12:30", "Harita modunu onayla"][..]),
            // least sure, pinned as today by decision: no money down, no question
            ("Alışverişi tamamla", &["Sepet", "Ürün", "Alışverişi tamamla"][..]),
            ("Temizliği Başlat", &["Temizliği Başlat"][..]),
            ("İade talebini oluştur", &["İade talebini oluştur"][..]),
        ] {
            assert_eq!(confirming(label, &sheet(lines)), None, "{label}");
            assert_eq!(risk_of_control(label, &sheet(lines)), None, "{label}");
        }
        // what a shop asks about its cookies stands over its prices
        for label in ["Tümünü kabul et", "Hepsini kabul et", "Accept all"] {
            let shop = |note: &str| sheet(&["Kahve makinesi 4.250 TL", note, label]);
            assert_eq!(confirming(label, &shop("Çerezleri kişiselleştirme için kullanıyoruz")), None, "{label}");
            assert_eq!(confirming(label, &shop("We use cookies")), None, "{label}");
            assert!(matches!(confirming(label, &shop("Satış koşulları")), Some(Confirming::Money(_))), "{label}");
        }
        assert!(matches!(confirming("Kabul et", &sheet(&["Toplam 100 TL", "Çerez politikası", "Kabul et"])), Some(Confirming::Money(_))), "says not what of it all");
        // an exempt word alone does not exempt another object, and accepting everything over a priced page asks
        for (label, lines) in [
            ("Haritadaki evi onayla", &["Toplam 100 TL", "Haritadaki evi onayla"][..]),
            ("Dil kursunu onayla", &["Toplam 100 TL", "Dil kursunu onayla"][..]),
            ("Tümünü kabul et", &["Toplam 100 TL", "Tümünü kabul et"][..]),
            ("Onaylıyorum", &["Toplam 100 TL", "Onaylıyorum"][..]),
        ] {
            assert!(matches!(confirming(label, &sheet(lines)), Some(Confirming::Money(_))), "{label}");
        }
        // the verb merely mentioned is no confirming press
        let swaps = sheet(&["Toplam 100 TL", "Onaylanan takaslar"]);
        assert_eq!((confirming("Onaylanan takaslar", &swaps), risk_of_control("Onaylanan takaslar", &swaps)), (None, None));
    }

    #[test]
    fn limits_keep_read_only_and_app_scope() {
        let limits = Limits { may_change: false, apps: Some(vec!["fixture.app".into()]) };
        assert_eq!([Role::Switch, Role::Slider, Role::Wheel, Role::Stepper].map(|role| limits.allow_pressing(role)), [false; 4]);
        let empty = Limits { may_change: false, apps: Some(Vec::new()) };
        assert_eq!([limits.allow_app("fixture.app"), limits.allow_app("fixture.other"), empty.allow_app("fixture.app")], [true, false, false]);
    }
}
