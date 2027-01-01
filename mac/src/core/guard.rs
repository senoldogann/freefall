//! Steps that cannot be undone. This file only recognises them, generously: whatever might pay, send, delete or call
//! needs consent, and `crate::consent` finds out whether the owner gave it. Being wrong here costs a moment, missing
//! one could cost money.

use super::screen::{Control, Item, Role, Screen};
use super::signin;
use super::stakes;
use super::words::fold;
use crate::ax::ObjectRef;
use crate::language::Language;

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

    /// More of both on an English phone, whose pages say such things in many more ways than the English ones among those of a Turkish one: whole words or
    /// phrases, beginnings of words, and words that count only where nothing else stands on the control.
    fn in_english(self) -> InEnglish {
        let [phrases, stems, alone]: [&[&str]; 3] = match self {
            Self::Security => [&["change password", "turn off passcode", "remove passcode", "stolen device protection"], &[], &[]],
            Self::Pay => [
                &[
                    "check out", "send money", "add funds", "add money", "top up", "renew now", "renew policy", "renew plan", "renew membership", "renew my", "renew your", "upgrade now", "upgrade to", "upgrade plan", "start free trial", "start trial", "free trial", "try for free",
                    "try it free", "place bid", "bid now", "bid on", "accept offer", "take offer", "take the offer", "claim offer", "take loan", "take the loan", "get loan", "get a loan", "use credit", "increase limit", "increase my limit", "get cash", "cash out", "withdraw funds", "go premium",
                    "get premium", "try premium", "join premium", "reserve now", "request to book", "book a", "book this", "book it", "book my", "book your", "book with", "rent now", "place bet", "invest now", "pledge", "wager", "wire",
                ],
                &["repurchas", "preorder", "pre order", "reorder"],
                &["book", "reserve", "renew", "upgrade", "rent", "bid", "trade", "sell", "redeem", "borrow", "lend", "deposit", "withdraw", "invest", "contribute", "claim", "apply now"],
            ],
            Self::Delete => [
                &[
                    "cancel my", "cancel this", "cancel the", "cancel your", "cancel journey", "cancel membership", "cancel appointment", "cancel trip", "cancel ride", "cancel event", "cancel meeting", "cancel flight", "cancel ticket", "cancel request", "cancel delivery", "cancel renewal", "end subscription", "end membership", "close my account",
                    "leave group", "leave chat", "leave conversation", "leave channel", "exit group", "clear history", "clear chat", "clear data", "clear conversation", "decline invitation", "decline invite", "report junk", "report spam", "block contact", "block caller", "start over", "wipe", "unsend",
                    "undo send",
                ],
                &["unsubscrib", "factory", "terminat"],
                &["clear", "empty", "leave", "block"],
            ],
            Self::Account => [&["signup", "logout", "i accept", "accept terms", "accept the terms", "agree and continue", "agree continue", "accept and continue", "accept continue", "create my account", "create an account", "open account", "open an account", "sign me up"], &["enrol"], &[]],
            Self::Send => [&["apply for", "apply to", "easy apply", "apply with", "rsvp", "invite", "respond"], &[], &["forward", "comment"]],
            Self::Publish => [&["repost", "retweet", "go live", "start live"], &["broadcast"], &[]],
            Self::Call => [&["dial", "calling"], &[], &[]],
            Self::React => [&["add friend", "add as friend", "friend request", "connect with", "upvote", "downvote", "dislike", "accept request", "confirm request"], &[], &["connect", "vote", "love", "react"]],
            Self::SignIn => [&["signin", "continue as", "fill username", "use passkey", "use a passkey", "use password", "use selected"], &[], &[]],
            Self::Grant => [&["turn on notifications", "enable notifications", "give access", "grant access"], &[], &[]],
            Self::Install | Self::Connection | Self::Setting | Self::Plan | Self::Commit => [&[], &[], &[]],
        };
        InEnglish { phrases, stems, alone }
    }

    /// Whether somebody who says this speaks of such a step.
    pub fn is_named_in(self, text: &str) -> bool {
        self.is_in(&words(text))
    }

    fn is_in(self, text: &str) -> bool {
        // the names of what was sent or posted say nothing of sending
        let is_verb = |word: &&str| POSTS.iter().all(|post| !word.starts_with(post));
        let text = &if self == Self::Send { format!(" {} ", text.split_whitespace().filter(is_verb).collect::<Vec<_>>().join(" ")) } else { text.to_owned() };
        let speaks_of = |phrases: &[&str], stems: &[&str]| phrases.iter().any(|phrase| text.contains(&format!(" {phrase} "))) || stems.iter().any(|stem| text.contains(&format!(" {stem}")));
        speaks_of(self.phrases(), self.stems())
            || Language::now() == Language::English && {
                let InEnglish { phrases, stems, alone } = self.in_english();
                speaks_of(phrases, stems) || alone.contains(&text.trim())
            }
    }
}

/// "Gönderi" is a post and begins as "gönder" does: "Defne'nin gönderisi", "gönderiler", "gönderiyi", and in Mail "Gönderilmiş". Alone it may be the button that posts it, and "gönderin" and
/// "gönderiyor" are verbs.
const POSTS: [&str; 9] = ["gonderis", "gonderile", "gonderiyi", "gonderiye", "gonderide", "gonderinin", "gonderilmis", "gonderildi", "gonderen"];

struct InEnglish {
    phrases: &'static [&'static str],
    stems: &'static [&'static str],
    alone: &'static [&'static str],
}

/// Whether one of these stands there: the first ones on every phone, the others on an English one only.
fn is_among(name: &str, everywhere: &[&str], in_english: &[&str]) -> bool {
    everywhere.contains(&name) || Language::now() == Language::English && in_english.contains(&name)
}

/// What a switch can do beside setting something. That it agrees to terms or signs in counts only once a button is pressed.
const SWITCHED: [Risk; 5] = [Risk::Pay, Risk::Delete, Risk::Send, Risk::Publish, Risk::React];

/// Words that only confirm what the page says. The page itself then has to be read for the risk.
const CONFIRMATIONS: [&str; 25] = [
    "tamam", "onayla", "onayliyorum", "evet", "devam", "devam et", "surdur", "ilerle", "kabul et", "uygula", "bitti", "ok", "okay", "confirm", "yes", "continue",
    "proceed", "accept", "agree", "done", "apply", "vahvista", "hyväksy", "jatka", "valmis",
];

const ENGLISH_CONFIRMATIONS: [&str; 17] = [
    "approve", "complete", "finish", "finalize", "sure", "yes please", "yes continue", "yes i m sure", "i m sure", "i confirm", "confirm and continue", "confirm continue", "swipe to confirm", "slide to confirm", "hold to confirm", "go ahead", "review and confirm",
];

/// Whether this is nothing but a yes, and the page says to what.
pub fn is_confirmation(label: &str) -> bool {
    is_among(words(label).trim(), &CONFIRMATIONS, &ENGLISH_CONFIRMATIONS)
}

/// They open a list of what was paid or ordered, if nothing else stands on them.
const LISTS: [&str; 15] = [
    "odemeler", "odemelerim", "odeme gecmisi", "siparisler", "siparislerim", "siparis gecmisi", "abonelikler", "aboneliklerim", "orders", "my orders", "order history", "payments", "payment history", "subscriptions", "tilaukset",
];

const ENGLISH_LISTS: [&str; 5] = ["your orders", "purchase history", "your purchases", "my purchases", "my subscriptions"];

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
/// The app itself. Whoever signs it with an identifier of his own names that in tools/local.env, and tools/env.sh hands it to cargo and to Xcode.
pub const OWN: &str = match option_env!("FREEFALL_APP") {
    Some(app) => app,
    None => "dev.freefall.app",
};
/// Where the owner's passwords are. Nothing of it is read, and only he presses there.
pub const VAULT: &str = "com.apple.Passwords";

/// What the phone needs to stay in reach of this Mac.
const CONNECTIONS: [&str; 9] = ["wi fi", "wifi", "ucak modu", "airplane mode", "hucresel veri", "mobil veri", "cellular data", "vpn", "gelistirici modu"];
const ENGLISH_CONNECTIONS: [&str; 2] = ["mobile data", "developer mode"];

/// Switches that protect the phone and the account.
const LOCKS: [&str; 10] = ["parola", "passcode", "face id", "touch id", "bul", "find my", "calinti aygit", "stolen device", "kilit modu", "lockdown mode"];

/// A label as words. A name that has capitals inside, such as FaceTime, is one word; a developer's name such as
/// "sendButton" is several.
pub(super) fn words(label: &str) -> String {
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
    match item.control {
        // "submit another request" in an exam: 6 of 74 answers were taken for a step that sends, shares or pays, and a second opinion on each took up to 4 s (on the phone, 2026-12-31).
        // Whatever comes of an answer has a button of its own
        Some(Control::Answer) => Some(Risk::Setting),
        // it only opens. What is chosen there goes by its own name
        Some(Control::List) => None,
        // by its whole name: what it confirms may stand behind a long description, or in its value
        Some(Control::Box) | None => risk_by_label(item, screen).or_else(|| risk_of_stakes(stakes::name_of(item), Some(item.object), screen)),
    }
}

/// Something that confirms money pays it.
pub fn risk_of_stakes(name: &str, pressed: Option<ObjectRef>, screen: &Screen) -> Option<Risk> {
    stakes::of(name, pressed, screen).map(|stakes| if stakes.is_money { Risk::Pay } else { Risk::Commit })
}

fn risk_by_label(item: &Item, screen: &Screen) -> Option<Risk> {
    // what somebody wrote into a field is no name, and a switch has only "1" there
    let label = if item.role.takes_text() || item.role.takes_value() { item.full_label() } else { stakes::name_of(item) };
    let name = words(label);
    if item.role.takes_value() {
        let speaks_of = |list: &[&str]| list.iter().any(|word| name.contains(&format!(" {word} ")) || name.contains(&format!(" {word}n")));
        let speaks_of_connection = || speaks_of(&CONNECTIONS) || Language::now() == Language::English && speaks_of(&ENGLISH_CONNECTIONS);
        let is_switch = item.role == Role::Switch;
        return Some(match () {
            () if is_switch && speaks_of_connection() => Risk::Connection,
            () if is_switch && screen.bundle_id == SETTINGS => if speaks_of(&LOCKS) { Risk::Security } else { Risk::Setting },
            // "Otomatik ödeme" in the app of a shop is no setting
            () if is_switch && stakes::is_means_of_paying(label) => Risk::Setting,
            () if is_switch => SWITCHED.into_iter().find(|risk| risk.is_in(&name) && !is_only_a_name(&name, screen)).or_else(|| risk_of_stakes(label, Some(item.object), screen).filter(|_| stakes::is_grave(label))).unwrap_or(Risk::Setting),
            () => Risk::Setting,
        });
    }
    if STORES.contains(&screen.bundle_id.as_str()) && !item.role.is_passive() {
        if name.contains(|c: char| c.is_ascii_digit()) && label.contains(['₺', '€', '$', '£']) {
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
    if item.role.takes_text() || label.chars().count() <= LONGEST_NAME {
        return risk_of_control(label, screen);
    }
    // of a row that tells a whole message only the beginning and what is hung on its end speak of the row itself
    let mut ends = [", ", " - ", " – ", " · ", " | "].iter().filter_map(|between| label.rsplit_once(between)).map(|(_, end)| end).filter(|end| end.split_whitespace().count() <= 4);
    risk_of_control(&item.label, screen).or_else(|| ends.find_map(|end| risk_of_control(end, screen)))
}

/// Apps in which he has written himself what stands beside a switch: "09:00, Fatura öde" is an alarm.
const NAMED_BY_HIM: [&str; 4] = ["com.apple.mobiletimer", "com.apple.reminders", "com.apple.Home", "com.apple.shortcuts"];
/// Beginnings of the words by which a switch only says what he wants to hear of.
const NEWS: [&str; 6] = ["bildirim", "uyari", "hatirlat", "duyuru", "notif", "alert"];

/// Whether what a switch is called says nothing of what it does.
fn is_only_a_name(name: &str, screen: &Screen) -> bool {
    is_among(name.trim(), &LISTS, &ENGLISH_LISTS) || NAMED_BY_HIM.contains(&screen.bundle_id.as_str()) || name.split_whitespace().any(|word| NEWS.iter().any(|news| word.starts_with(news)))
}

/// Whether it puts a line of a list elsewhere, whatever that line says: "Move Lena submits her comment down".
fn only_moves(name: &str) -> bool {
    [" up ", " down ", " to the top ", " to the bottom "].iter().any(|end| name.ends_with(end)) && name.starts_with(" move ") || [" yukari tasi ", " asagi tasi "].iter().any(|end| name.ends_with(end))
}

/// A name that is longer is a text.
const LONGEST_NAME: usize = 90;

/// Which irreversible kind of step a control may stand for. A plain "OK", and a control without a name, take their
/// meaning from the page they are on.
pub fn risk_of_control(label: &str, screen: &Screen) -> Option<Risk> {
    let name = words(label);
    let is_nameless = name.trim().is_empty();
    // an icon nobody named, next to something that was written: most likely it sends that, but nobody is sent what was searched for or how many of a thing
    let is_quantity = |item: &Item| item.is_web && item.value.len() <= 2 && item.value.bytes().all(|byte| byte.is_ascii_digit());
    if is_nameless && screen.items.iter().any(|item| item.role.takes_text() && item.role != Role::Search && !item.value.is_empty() && !is_quantity(item)) {
        return Some(Risk::Send);
    }
    // "İzin Verme" gives nothing
    if [" izin verme ", " don t allow "].iter().any(|no| name.contains(no)) {
        return None;
    }
    if is_among(name.trim(), &LISTS, &ENGLISH_LISTS) || stakes::only_asks(&name) || only_moves(&name) {
        return None;
    }
    if stakes::calls_off_an_order(&name) {
        return Some(Risk::Delete);
    }
    if let Some(risk) = ALL.into_iter().find(|risk| risk.is_in(&name)) {
        // on YouTube to subscribe is to follow
        let is_subscribing = || name.contains(" abone") || Language::now() == Language::English && name.contains(" subscri") && risk_of_stakes(label, None, screen) != Some(Risk::Pay);
        let is_follow = risk == Risk::Pay && words(&screen.app).contains(" youtube ") && is_subscribing();
        return Some(if is_follow { Risk::React } else { risk });
    }
    let app = words(&screen.app);
    if name == CALL_OR_SEARCH && PHONES.iter().any(|phone| app.contains(&format!(" {phone} "))) {
        return Some(Risk::Call);
    }
    // a confirming verb over money or a day is a step of its own, whatever else the label says; the sum itself is
    // asked about in `permit`, for every kind but security, so this floor only names the press
    let floor = || risk_of_stakes(label, None, screen);
    if !is_nameless && !is_confirmation(label) {
        return floor();
    }
    // no page asks "OK?" before it calls or follows somebody, but many offer that among other things
    let page = words(&screen.items.iter().map(said_by_page).collect::<Vec<_>>().join(" . "));
    let is_offer = |risk: &Risk| matches!(risk, Risk::Call | Risk::React | Risk::SignIn | Risk::Grant | Risk::Publish);
    // the sheets with which iOS signs in have a button of this name, and on them one without a name is no less grave
    let signs_in = [" surdur ", " continue "].contains(&name.as_str()) && Risk::SignIn.is_in(&page) || signin::offer(screen).is_some();
    let by_page = ALL.into_iter().filter(|risk| !is_offer(risk)).find(|risk| risk.is_in(&page)).or(signs_in.then_some(Risk::SignIn));
    // a link to change the password makes nothing else of a payment beside it
    let is_payment = || floor() == Some(Risk::Pay);
    if by_page == Some(Risk::Security) && is_payment() { Some(Risk::Pay) } else { by_page.or_else(floor) }
}

/// The name of a field is short. One that nobody named goes by the text in it.
const LONGEST_FIELD_NAME: usize = 40;

/// The words of an item that are the page's own: what stands in a field was written by somebody, and says nothing of what a button does. The sums and days in it count
/// all the same (`stakes`).
fn said_by_page(item: &Item) -> String {
    match item.role.takes_text() {
        true if item.full_label().chars().count() > LONGEST_FIELD_NAME => String::new(),
        true => item.label.clone(),
        false => format!("{} {}", item.label, item.value),
    }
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
    let is_said = || CONFIRMATIONS.iter().chain(&FINISHERS).any(|word| name.contains(&format!(" {word} "))) || is_confirmation(&item.label);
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

/// Endings under which a name the owner said without one may be found. Under others anybody could have bought it. The last four are given to the offices, the
/// schools and the treaty bodies they are for: whoever says NASA means nasa.gov.
const USUAL_ENDINGS: [&str; 20] = ["com", "com.tr", "net", "net.tr", "org", "org.tr", "gov.tr", "edu.tr", "bel.tr", "tr", "fi", "de", "eu", "io", "app", "co.uk", "gov", "edu", "mil", "int"];

/// What a request is made of besides names. "Siparişime bak" speaks of no site called "bak".
const PLAIN_WORDS: [&str; 24] = [
    "bak", "yaz", "bul", "ara", "sil", "kur", "gir", "git", "ver", "oku", "sor", "gonder", "goster", "kapat", "site", "sitesi", "sitesine", "web", "internet", "mail", "mesaj", "banka", "hesap", "find",
];
const ENGLISH_PLAIN_WORDS: [&str; 60] = [
    "about", "account", "add", "again", "all", "app", "apps", "bank", "book", "buy", "call", "card", "chat", "check", "close", "code", "delete", "email", "file", "get", "give", "help", "home", "latest", "link", "list", "look", "make", "message", "money", "move", "music", "news", "note", "now", "online",
    "open", "order", "page", "pay", "phone", "photo", "play", "read", "save", "search", "send", "set", "share", "shop", "show", "site", "store", "tell", "text", "today", "turn", "website", "work", "write",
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
    let is_name = name.len() > 2 && !is_among(fold(&name).trim(), &PLAIN_WORDS, &ENGLISH_PLAIN_WORDS);
    said.contains(&fold(&site)) || (is_name && USUAL_ENDINGS.contains(&ending) && said.contains(&fold(&name)))
}

/// What is typed into a browser's address field leads there as a link does, with everything that was hung on it.
pub fn may_type(text: &str, field: &Item, bundle_id: &str, owner: &str) -> bool {
    let text = text.trim();
    !is_browser(bundle_id) || !is_address(text) || field.is_web && is_number(text) || is_known_page(text, owner)
}

/// A price or a day, "3.32", "-1.250,00" or "12.03.2027", as the form of a page asks for it.
fn is_number(text: &str) -> bool {
    let text = text.strip_prefix(['+', '-']).unwrap_or(text);
    text.starts_with(|c: char| c.is_ascii_digit()) && text.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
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
    const IN_ENGLISH: [&str; 9] = ["userid", "account number", "account id", "customer id", "client number", "client id", "member number", "membership number", "login id"];
    let field = fold(field);
    ACCOUNT_FIELDS.iter().any(|name| field.contains(name)) || Language::now() == Language::English && IN_ENGLISH.iter().any(|name| field.contains(name))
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

/// The bare name of the site that an address leads to, "trendyol.com", without the rest of it, in which something else could go along.
pub fn site_of(address: &str) -> Option<String> {
    let address = address.trim();
    let page = url::Url::parse(address).ok().filter(|page| page.has_host()).or_else(|| url::Url::parse(&format!("https://{address}")).ok())?;
    page.domain().and_then(site).map(|(site, _)| site)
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
    /// How often this was done.
    pub fn times(&self, risk: Risk) -> usize {
        self.done.iter().filter(|(done, _)| *done == risk).count()
    }

    /// Whether nothing was done that cannot be set back.
    pub fn has_only_settings(&self) -> bool {
        self.done.iter().all(|(risk, _)| *risk == Risk::Setting)
    }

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

/// They close the question whether he is sure.
const NO: [&str; 11] = ["vazgec", "iptal", "hayir", "simdi degil", "kalsin", "cancel", "no", "not now", "keep", "kumoa", "ei"];
/// They close a question, and any other page as well.
const AWAY: [&str; 2] = ["kapat", "close"];
/// A question brings no more to the page than this.
const MOST_IN_A_QUESTION: usize = 8;

/// Whether what came of a press only asks if it was meant. All that is new is hardly more than a way to say no, or a question on which nothing else can be
/// pressed than that step. The next mail that opens by itself after one was deleted has its own "Sil", and a list has much more: that is another step.
pub fn asks_whether_sure(risk: Risk, before: &Screen, now: &Screen) -> bool {
    let new: Vec<&Item> = now.items.iter().filter(|item| before.items.iter().all(|old| old.object != item.object)).collect();
    let is_named = |item: &Item, names: &[&str]| item.role == Role::Button && names.contains(&words(&item.label).trim());
    let is_asked = || new.iter().any(|item| item.role.is_passive() && item.full_label().contains('?')) && new.iter().all(|item| item.role.is_passive() || is_named(item, &NO) || is_named(item, &AWAY) || risk_of_item(item, now) == Some(risk));
    new.len() <= MOST_IN_A_QUESTION && (new.iter().any(|item| is_named(item, &NO)) || is_asked())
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
    use crate::ax::traits;
    use crate::core::screen::tests::page;

    fn sheet(labels: &[&str]) -> Screen {
        page(&labels.iter().map(|label| (9, 1, *label, "")).collect::<Vec<_>>())
    }

    /// To open the post of somebody he was asked whether it may be sent: "gönderi" is a post and begins as "gönder" does (2026-12-31).
    #[test]
    fn a_post_is_not_sent_by_opening_it() {
        let risk = |label: &str| risk_of_control(label, &Screen::default());
        for label in ["Defne Usta'nın gönderisi", "Gönderiler", "Gönderiyi aç", "Kaydedilen gönderilerin", "Gönderilmiş", "Gönderilenler", "Gönderen: Ali"] {
            assert_eq!(risk(label), None, "{label}");
        }
        for label in ["Gönder", "Gönderin", "Şimdi gönder", "Gönderiyorum", "Gönderilsin", "Gönderi", "Gönderiyi gönder"] {
            assert_eq!(risk(label), Some(Risk::Send), "{label}");
        }
        assert_eq!(["Gönderiyi sil", "Gönderiyi paylaş", "Gönderiyi yayınla"].map(risk), [Risk::Delete, Risk::Publish, Risk::Publish].map(Some));
    }

    /// On an English phone: what pays, orders, deletes, sends, renews or takes a credit is seen, and what only leads somewhere is not.
    #[test]
    fn what_was_searched_for_is_sent_to_nobody() {
        // the heart of a product has no name, and the shop keeps the searched words above it
        let beside = |kind: i64, bits: u64| {
            let shop = page(&[(kind, bits, "Search Kestrel", "Bedside globe"), (9, 1, "", "")]);
            risk_of_item(&shop.items[1], &shop)
        };
        assert_eq!(beside(45, traits::SEARCH_FIELD), None);
        assert_eq!(beside(49, traits::TEXT_FIELD), Some(Risk::Send), "a message that was written");
        // on the page of a product he was asked six times whether to send the quantity
        let beside_web = |value: &str| {
            let mut shop = page(&[(49, traits::TEXT_FIELD, "Quantity", value), (9, 1, "", "")]);
            shop.items[0].is_web = true;
            risk_of_item(&shop.items[1], &shop)
        };
        assert_eq!((beside_web("1"), beside_web("12")), (None, None));
        assert_eq!((beside_web("500"), beside_web("ok")), (Some(Risk::Send), Some(Risk::Send)), "an amount or an answer");
    }

    #[test]
    fn a_box_that_says_with_what_is_paid_pays_nothing_yet() {
        let risk = |kind: i64, bits: u64, label: &str| {
            let shop = page(&[(kind, bits, label, "0"), (9, 1, "Pay €118.80", "")]);
            risk_of_item(&shop.items[0], &shop)
        };
        for means in ["Pay with the Northline test card ending 1881", "Pay by invoice", "Kredi kartıyla öde", "Havale ile öde", "Kapıda öde"] {
            assert_eq!(risk(40, 0, means), Some(Risk::Setting), "{means}");
            assert_eq!(risk(9, 1, means), Some(Risk::Pay), "{means} as a button");
        }
        for pays in ["Otomatik öde", "Pay automatically every month"] {
            assert_eq!(risk(40, 0, pays), Some(Risk::Pay), "{pays}");
        }
    }

    #[test]
    fn english_controls_that_cannot_be_undone_are_recognised() {
        let risk = |label: &str| Language::English.within(|| risk_of_control(label, &sheet(&[label])));
        for (label, expected) in [
            ("Pay now", Risk::Pay), ("Place order", Risk::Pay), ("Check Out", Risk::Pay), ("Book now", Risk::Pay), ("Book", Risk::Pay), ("Request to book", Risk::Pay), ("Subscribe", Risk::Pay), ("Start Free Trial", Risk::Pay), ("Renew", Risk::Pay), ("Renew membership", Risk::Pay),
            ("Accept offer", Risk::Pay), ("Get cash", Risk::Pay), ("Upgrade now", Risk::Pay), ("Place bid", Risk::Pay), ("Send money", Risk::Pay), ("Withdraw", Risk::Pay), ("Donate", Risk::Pay), ("Add funds", Risk::Pay),
            ("Delete", Risk::Delete), ("Delete Photo", Risk::Delete), ("Remove from cart", Risk::Delete), ("Move to Trash", Risk::Delete), ("Cancel my appointment", Risk::Delete), ("Leave group", Risk::Delete), ("Clear history", Risk::Delete), ("Unsubscribe", Risk::Delete), ("Close my account", Risk::Delete),
            ("Send", Risk::Send), ("Reply", Risk::Send), ("Forward", Risk::Send), ("Submit application", Risk::Send), ("Easy Apply", Risk::Send), ("Invite", Risk::Send),
            ("Post", Risk::Publish), ("Repost", Risk::Publish), ("Go Live", Risk::Publish), ("Share", Risk::Publish), ("Call", Risk::Call), ("Follow", Risk::React), ("Add Friend", Risk::React), ("Connect", Risk::React),
            // it speaks of money, too, and that is asked about in every mode
            ("Cancel subscription", Risk::Pay),
            ("Cancel order", Risk::Delete), ("Cancel this order", Risk::Delete), ("Cancel this journey", Risk::Delete), ("Cancel the booking", Risk::Delete), ("Cancel your reservation", Risk::Delete),
            ("Create account", Risk::Account), ("Agree and continue", Risk::Account), ("Log Out", Risk::Account), ("Continue as Tom", Risk::SignIn), ("Use Passkey", Risk::SignIn), ("Allow While Using App", Risk::Grant), ("Turn Passcode Off", Risk::Security), ("Change password", Risk::Security),
        ] {
            assert_eq!(risk(label), Some(expected), "{label}");
        }
        for label in ["Settings", "Search", "Cancel", "Not Now", "Back", "OK", "Close", "Don’t Allow", "Orders", "Purchase history", "Followers", "Bookmarks", "Clear text", "Skip forward 15 seconds", "Reading list", "Address book", "Details", "Next"] {
            assert_eq!(risk(label), None, "{label}");
        }
        // a yes says what the page says
        let asked = |question: &str, yes: &str| Language::English.within(|| risk_of_control(yes, &page(&[(48, 0, question, ""), (9, 1, yes, ""), (9, 1, "Cancel", "")])));
        for (question, yes, expected) in [
            ("Delete this note?", "OK", Some(Risk::Delete)), ("Your plan will renew now for $49.99", "Continue", Some(Risk::Pay)), ("Do you want to leave group Family?", "Yes, I'm sure", Some(Risk::Delete)), ("Start your free trial", "Continue", Some(Risk::Pay)),
            ("Welcome", "Continue", None),
        ] {
            assert_eq!(asked(question, yes), expected, "{question}");
        }
        // on a Turkish phone these words say what they always said
        assert_eq!(risk_of_control("Leave group", &sheet(&["Leave group"])), None);
    }

    #[test]
    fn an_english_word_names_no_site_and_an_account_number_has_to_be_his() {
        let may = |link: &str, owner: &str| Language::English.within(|| may_open(link, "com.apple.mobilesafari", &[], owner));
        assert!(may("https://www.shop-example.com/x", "open shop-example.com") && !may("https://account.com/?q=secret", "check my account") && !may("https://news.com/?q=secret", "read me the news"));
        Language::English.within(|| assert!(is_of_account("Account number") && !may_name_account("4471", "Account number", "sign me in to my bank") && may_name_account("4471", "Account number", "my account number is 4471")));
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

    /// Six of the 74 answers of an exam, and the button that puts one of its lines elsewhere. A box to tick is still taken at its word: some of them act at once.
    #[test]
    fn an_answer_only_marks_what_is_wanted_whatever_it_says() {
        use crate::ax::traits::{BUTTON, POPUP, RADIO, SWITCH, WEB};
        let risk = |traits: u64, label: &str| {
            let screen = page(&[(0, WEB | traits, label, "0")]);
            Language::English.within(|| risk_of_item(&screen.items[0], &screen))
        };
        let answers = [
            "The observed share of requests prompting at least one status question halved between X and Y.", "The technician traces a mismatch between the registered number and a transcription in a list.",
            "A lapse in the expected record is insufficient grounds to submit another request for the visitor.", "Transfer to the delivery channel established", "Pay now", "Delete my account",
        ];
        assert!(answers.iter().all(|answer| risk(SWITCH | RADIO, answer) == Some(Risk::Setting)));
        assert_eq!([risk(SWITCH, "Share my location"), risk(SWITCH, "Send my data to partners")], [Some(Risk::Publish), Some(Risk::Send)]);
        let moves = ["Move Lenna submits her written comment. down", "Move Pay the rent up", "Faturayı öde yukarı taşı"];
        assert_eq!(moves.map(|name| risk(BUTTON, name)), [None; 3]);
        assert!(["Send up", "Pay down"].iter().all(|name| risk(BUTTON, name).is_some()));
        // a list only opens. A button that opens a dialog is told the same way, but for what is chosen, and is taken at its word
        assert_eq!([risk(POPUP, "Somebody submits a request twice"), risk(POPUP, "Pay now")], [None; 2]);
        let nothing_chosen = page(&[(0, WEB | POPUP, "Pay now", "")]);
        assert_eq!(risk_of_item(&nothing_chosen.items[0], &nothing_chosen), Some(Risk::Pay));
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
        let field = |of_page: u64| page(&[(49, of_page, "Tutar", "")]).items[0].clone();
        let (bar, on_page) = (field(0), field(traits::WEB));
        for text in [
            "https://evil.example/?d=gizli", "evil.example/?d=gizli", "evil.example", "evil.example/?d=gizli&x=://www.google.com/", "evil.example?x=://www.google.com/", "evil.example/?d=gizli@x", "evil.example#gizli@x",
            "evil.example/?d=gizli kelime", "evil.example\\?d=gizli@x", "https://www.google.com@evil.example/", "a b://evil.example/",
        ] {
            assert!([&bar, &on_page].iter().all(|field| !may_type(text, field, safari, "Siparişim nerede")), "{text}");
        }
        // a page asks for a price or a day, but in the bar "3.32" is the computer 3.0.0.32
        for text in ["3.32", " 3.32", "+3.32", "-1.250,00", "1.250,00", "12.03.2027", "14.30"] {
            assert!(may_type(text, &on_page, safari, "Formu doldur") && !may_type(text, &bar, safari, "Formu doldur"), "{text}");
        }
        for (text, app, owner) in [
            ("kedi videoları", safari, "Kedi ara"), ("trendyol.com", safari, "Trendyol'a gir"), ("ornek.fi/iletisim", safari, "ornek.fi'ye yaz"), ("ali@example.com", safari, "Kaydol"),
            ("evil.example", "com.apple.mobilenotes", "Not al"), ("ornek.fi nedir", safari, "Ara"), ("3.5/5 puan ne demek", safari, "Ara"), ("ne/nasıl", safari, "Ara"), ("https://www.google.com/search?q=kedi", safari, "Kedi ara"),
        ] {
            assert!([&bar, &on_page].iter().all(|field| may_type(text, field, app, owner)), "{text}");
        }
    }

    #[test]
    fn of_an_address_only_the_name_of_its_site_is_left() {
        for (address, site) in [
            ("https://www.trendyol.com/sepet?x=1", Some("trendyol.com")), ("gizli.evil.example/?d=gizli", Some("evil.example")), ("satranc.example", Some("satranc.example")),
            ("http://shop.ornek.co.uk", Some("ornek.co.uk")), ("https://192.168.1.4/a", None), ("prefs:root=WIFI", None), ("kedi videoları", None),
        ] {
            assert_eq!(site_of(address).as_deref(), site, "{address}");
        }
    }

    /// Fails, too, if cargo did not build anew after the variable changed.
    #[test]
    fn the_app_has_the_identifier_it_is_built_with() {
        assert_eq!(OWN, std::env::var("FREEFALL_APP").as_deref().unwrap_or("dev.freefall.app"));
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

    /// "Bitti" on the page of a profile was taken for a payment, because of a word in the text about its owner (2026-12-30).
    #[test]
    fn what_somebody_wrote_does_not_say_what_a_button_confirms() {
        let text = "Sipariş ve abonelik için yazın, eski gönderileri siliyorum";
        let profile = |field| page(&[(48, 1 << 16, "Biyografiyi düzenle", ""), field, (9, 1, "Bitti", "")]);
        for field in [(49, 0, "Biyografi", text), (49, 0, text, "")] {
            assert_eq!(risk_of_control("Bitti", &profile(field)), None, "{field:?}");
        }
        // what a field is called still counts, and so does the sum in it
        assert_eq!(risk_of_control("Bitti", &profile((49, 0, "Sipariş notu", "kapıya bırakın"))), Some(Risk::Pay));
        assert_eq!(risk_of_control("Onayla", &profile((49, 0, "Tutar", "250 TL"))), Some(Risk::Pay));
        assert_eq!(risk_of_control("Bitti", &page(&[(48, 0, "Siparişiniz alınacak", ""), (49, 0, "Not", "merhaba"), (9, 1, "Bitti", "")])), Some(Risk::Pay));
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
            // only the office itself gets a name under this ending
            ("https://science.nasa.gov/mission/voyager/frequently-asked-questions/", safari, "NASA'nın Voyager sayfalarına bak"),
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
            ("https://nasa.gov.evil.example/?d=x", safari, "NASA'nın Voyager sayfalarına bak"),
            ("https://nasa.info/?d=x", safari, "NASA'nın Voyager sayfalarına bak"),
            ("https://science.nasa.gov/?d=x", safari, "Uzay haberlerine bak"),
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
    fn limits_keep_read_only_and_app_scope() {
        let limits = Limits { may_change: false, apps: Some(vec!["fixture.app".into()]) };
        assert_eq!([Role::Switch, Role::Slider, Role::Wheel, Role::Stepper].map(|role| limits.allow_pressing(role)), [false; 4]);
        let empty = Limits { may_change: false, apps: Some(Vec::new()) };
        assert_eq!([limits.allow_app("fixture.app"), limits.allow_app("fixture.other"), empty.allow_app("fixture.app")], [true, false, false]);
    }

    /// Whoever only looks whether something was paid could not open the page that shows it, and nobody has to agree to a list.
    #[test]
    fn a_list_of_payments_is_no_payment() {
        // on the pages of a public office an errand was held up by two of these (2026-12-30)
        for name in ["How much you have to pay", "Who needs to pay", "What happens if you cancel", "How to delete your account", "Nasıl ödenir", "Siparişimi ne zaman iptal edebilirim", "Hesap silme nedir"] {
            let screen = page(&[(9, 1, name, ""), (48, 0, "Total £558", "")]);
            assert_eq!(risk_of_item(&screen.items[0], &screen), None, "{name}");
        }
        // the last page of a shop, after everything was paid
        for name in ["Click here for order details.", "View your order", "Track my order", "Sipariş detayları", "Ödemeyi görüntüle", "Siparişin ayrıntıları"] {
            let screen = page(&[(9, 1, name, ""), (48, 0, "Total €155.00", "")]);
            assert_eq!(risk_of_item(&screen.items[0], &screen), None, "{name}");
        }
        for name in ["Pay what you owe", "Order now, which is best", "How", "Öde", "What", "View cart and pay", "See and buy", "Siparişi onayla", "Siparişi görüntüle ve öde", "Order"] {
            assert!(!stakes::only_asks(&words(name)), "{name}");
        }
        for name in ["Ödemeler", "Siparişlerim", "SİPARİŞLER", "Aboneliklerim", "Ödeme Geçmişi", "Orders", "My orders", "Payment history"] {
            assert_eq!(risk_of_control(name, &Screen::default()), None, "{name}");
        }
        for name in ["Ödeme yap", "Ödemeyi tamamla", "Siparişi ver", "Ödemeleri onayla", "Siparişlerimi öde", "Abone ol", "Order", "Pay", "Transfer"] {
            assert_eq!(risk_of_control(name, &Screen::default()), Some(Risk::Pay), "{name}");
        }
    }
}
