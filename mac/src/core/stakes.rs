//! What a press confirms. "Onayla" says nothing about it, the page does: a sum of money, a day, both or neither. Which sum will be taken nobody can
//! read out of a page for certain, so nothing is picked out: the lines that speak of money or a day go to the owner as they stand, and they are what
//! his yes is for.

use super::guard::{Risk, words};
use super::screen::{Item, Role, Screen};
use crate::ax::ObjectRef;
use crate::language::Language;

/// The lines of the page that a confirming press is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stakes {
    /// Without it they speak of a day or a time only.
    pub is_money: bool,
    pub whose: Whose,
    pub lines: Vec<Told>,
    /// How many more there are than he can take in at once.
    pub others: usize,
}

/// Who agrees to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// This press takes money: only he does.
    His,
    /// It may take money: he does, unless whoever judges is sure that it does no harm.
    HisUnlessHarmless,
    /// Whoever judges, with these lines before them.
    Judged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    pub text: String,
    /// It stands on something else that can be pressed, while the page says what is to be paid: it may be an advert that turns.
    pub is_offer: bool,
}

impl Stakes {
    pub fn text(&self) -> String {
        let more = (self.others > 0).then(|| format!("… +{}", self.others));
        self.lines.iter().map(|line| shortened(&line.text)).chain(more).collect::<Vec<_>>().join(" · ")
    }

    /// What he agrees to.
    fn agreed(&self) -> Vec<&str> {
        self.lines.iter().filter(|line| !line.is_offer).map(|line| line.text.as_str()).collect()
    }

    /// Whether nothing but clocks has changed since. `later` and `newer` are two looks a moment apart: what is another one in both of them runs by
    /// itself. A sum is no clock, and no more lines may have changed than clocks run.
    pub fn still_hold(&self, later: Option<&Self>, newer: Option<&Self>) -> bool {
        let (Some(later), Some(newer)) = (later, newer) else { return false };
        let gone = |from: &Self, to: &Self| {
            let there: Vec<String> = to.agreed().into_iter().map(str::to_owned).collect();
            from.agreed().into_iter().filter(|line| !there.iter().any(|other| other == line)).map(without_its_time).collect::<Vec<_>>()
        };
        let clocks = gone(later, newer);
        let is_clocks = |lines: Vec<String>| lines.len() <= clocks.len() && lines.iter().all(|line| clocks.contains(line));
        self.is_money == newer.is_money && is_clocks(gone(self, newer)) && is_clocks(gone(newer, self))
    }
}

/// A number and what it counts: "486,20" lira are not "486,20" euros.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amount {
    pub number: String,
    currency: String,
}

/// The number that a word is written around: "486,20" of "(486,20)".
pub fn number_of(word: &str) -> String {
    let number: String = word.chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',')).collect();
    number.trim_matches(['.', ',']).to_owned()
}

/// The different sums in a text: numbers with their currency right beside them. "Vadesiz TL, 4471" is an account.
pub fn amounts(text: &str) -> Vec<Amount> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let has_digit = |token: &str| token.contains(|c: char| c.is_ascii_digit());
    let unit_at = |at: usize| tokens.get(at).filter(|token| !has_digit(token)).and_then(|token| currency(token.trim_matches(|c: char| !c.is_alphanumeric() && !is_sign(c))));
    let mut found: Vec<Amount> = Vec::new();
    for (at, token) in tokens.iter().enumerate().filter(|(_, token)| has_digit(token)) {
        let inside = || runs(token).iter().find_map(|run| currency(run));
        let behind = || (!token.ends_with([',', ':', ';'])).then_some(at + 1).and_then(unit_at);
        let before = || at.checked_sub(1).filter(|before| !tokens[*before].ends_with([',', ':', ';'])).and_then(unit_at);
        let Some(currency) = inside().or_else(behind).or_else(before) else { continue };
        let amount = Amount { number: number_of(token), currency };
        if !found.contains(&amount) {
            found.push(amount);
        }
    }
    found
}

/// One name for all the ways to write a currency. Its hundredth is another one: 50 kuruş are not 50 lira.
fn currency(run: &str) -> Option<String> {
    const SAME: [(&str, &[&str]); 4] = [("tl", &["₺", "tl", "try", "lira"]), ("eur", &["€", "eur", "euro", "avro"]), ("usd", &["$", "usd", "dolar", "dollar"]), ("gbp", &["£", "gbp", "sterlin", "pound"])];
    if !names_a_currency(run) {
        return None;
    }
    let folded = words(&run.to_lowercase());
    let name = if run.starts_with(is_sign) { run } else { folded.trim() };
    Some(SAME.iter().find(|(_, ways)| ways.iter().any(|way| name.starts_with(way))).map_or(name, |(one, _)| one).to_owned())
}

/// What stays the same of a clock from one moment to the next. In a line with a sum only the time may be another one, also where the sum names no currency.
fn without_its_time(line: &str) -> String {
    if !names_money(line) && !is_total(line) && !ends_in_a_price(line) {
        return shape(line);
    }
    // "04:59", but not "Toplam:340"
    let is_time = |word: &str| word.contains(':') && word.trim_matches([',', '.', '(', ')']).split(':').all(|part| (1..=2).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit()));
    let still = |word: &str| if is_time(word) { shape(word) } else { word.to_owned() };
    line.split(' ').map(still).collect::<Vec<_>>().join(" ")
}

/// Whether one of the words of a list, or of what is added to it on an English phone, fits.
fn any_of(everywhere: &[&str], in_english: &[&str], fits: impl Fn(&str) -> bool) -> bool {
    everywhere.iter().any(|word| fits(word)) || Language::now() == Language::English && in_english.iter().any(|word| fits(word))
}

/// So many lines he can take in at once. How many more there are he is told.
const MOST: usize = 4;
/// Of a longer line only what stands around the money and the days.
const LONGEST: usize = 120;

/// They say themselves that they take money. "Ödemeye geç", "Go to checkout" and "Siparişlerim" only lead somewhere.
const PAYS: [&str; 28] = [
    "hemen kullan", "krediyi kullan", "limiti kullan", "hemen yenile", "simdi yenile", "policeyi yenile", "renew now",
    "ode", "odeme yap", "simdi al", "hemen al", "satin al", "siparis ver", "siparisi ver", "bagis yap", "rezervasyon yap", "pay", "pay now", "buy", "buy now", "purchase", "place order", "place your order", "order now", "book now", "donate", "maksa", "osta",
];
const PAYS_IN_ENGLISH: [&str; 54] = ["renew", "renew policy", "use credit", "use now", "use my credit", "get funds", "get my funds", "get cash", "get my money", "get the money", "accept offer", "take offer", "take the offer", "claim offer", "apply now", "get loan", "take loan", "take the loan", "borrow", "borrow now", "increase limit", "increase my limit", "start free trial", "start trial", "try for free", "try it free", "upgrade", "upgrade now", "reserve", "reserve now", "book", "book it", "rent", "rent now", "add funds", "tip", "contribute", "pledge", "submit order", "place my order", "order", "preorder", "pre order", "buy it now", "get tickets", "bid", "bid now", "withdraw", "withdraw funds", "cash out", "deposit", "invest", "invest now", "send payment"];
/// They pay, too, but where nothing else stands on them they as often open the page on which that is done, as in the menu of a bank.
const OPENS: [&str; 8] = ["fatura ode", "kredi karti ode", "havale yap", "eft yap", "transfer yap", "abone ol", "subscribe", "checkout"];
const OPENS_IN_ENGLISH: [&str; 6] = ["check out", "view cart and pay", "apply now", "upgrade", "book", "reserve"];
/// They say that they lead there, and nothing else stands on them. The page behind them has the button that pays, and that one asks.
const LEADS_THERE: [&str; 3] = ["go to checkout", "proceed to checkout", "continue to checkout"];
/// Somebody without an account has given neither an address nor a way to pay, so these lead there, too.
const AS_GUEST: [&str; 11] = [
    "checkout as guest", "check out as guest", "checkout as a guest", "check out as a guest", "guest checkout", "continue as guest", "continue as a guest", "uye olmadan devam et", "uyeliksiz devam et", "misafir olarak devam et", "misafir olarak devam",
];
/// They lead there from a basket that says neither with what would be paid nor where to. Anywhere else they may take the order with what is kept.
const FROM_A_BASKET: [&str; 4] = ["checkout", "check out", "sepeti onayla", "alisverisi tamamla"];
/// What a basket is called in its heading.
const BASKETS: [&str; 16] = [
    "shopping cart", "your shopping cart", "cart", "your cart", "my cart", "basket", "your basket", "my basket", "shopping basket", "bag", "your bag", "my bag", "shopping bag", "sepet", "sepetim", "alisveris sepetim",
];
/// Beside the number of things in a heading of a basket.
const THINGS: [&str; 4] = ["item", "items", "product", "urun"];
/// Beginnings of what a line says that tells with what would be paid, or where to an order would go.
const HOW_AND_WHERE: [&str; 56] = [
    "visa", "mastercard", "master card", "maestro", "amex", "american express", "troy", "credit card", "debit card", "kredi kart", "banka kart", "saved card", "kayitli kart", "apple pay", "google pay", "paypal", "shop pay", "mobilepay", "klarna", "wallet", "cuzdan",
    "invoice", "fatura", "cash on delivery", "pay on delivery", "kapida", "bank", "havale", "eft", "iban", "direct debit", "payment method", "odeme yontem", "odeme sekli", "pay with", "paying with", "pay by",
    "deliver to", "delivering to", "delivery to", "delivery address", "shipping address", "shipping to", "ship to", "billing address", "send to", "teslimat adres", "teslim adres", "teslim edilecek", "gonderim adres", "gonderilecek adres", "adresime", "adresine", "adrese teslim", "address book", "kayitli adres",
];
/// A line with one of these is about the order, whatever it says of the site beside it.
const OF_AN_ORDER: [&str; 14] = ["order", "delivery", "booking", "reservation", "appointment", "trip", "flight", "ticket", "siparis", "teslim", "kargo", "rezervasyon", "randevu", "bilet"];
/// With these a name begins that asks or explains something: "How much you have to pay", "Who needs to pay".
const ASKS_FIRST: [&str; 7] = ["how", "who", "what", "when", "where", "why", "which"];
/// In Turkish the verb stands at the end, so such a word may be anywhere: "Nasıl ödenir", "Siparişi ne zaman iptal edebilirim".
const ASKS: [&str; 7] = ["nasil", "neden", "ne zaman", "ne kadar", "kimler", "nerede", "nedir"];
/// "View your order", "Click here for order details", "Sipariş detayları", "Ödemeyi görüntüle".
const SHOWS_FIRST: [&str; 5] = ["view", "see", "show", "track", "click here for"];
const SHOWS_LAST: [&str; 3] = ["detay", "goruntule", "ayrinti"];
/// On the line of what he has, not of what he pays.
const HOLDINGS: [&str; 6] = ["bakiye", "varlik", "birikim", "balance", "saldo", "puan"];
const HOLDINGS_IN_ENGLISH: [&str; 3] = ["savings", "points", "available"];
/// On what is drawn aside instead of pressed.
const SLIDES: [&str; 6] = ["kaydir", "surukle", "cekerek", "slide", "swipe", "pyyhkäise"];

/// Whole words, folded. A label that merely mentions one, as "Onaylanan takaslar" does, confirms nothing.
const VERBS: [&str; 25] = [
    "onayla", "onayliyorum", "onaylayin", "onaylayip", "onaylamak", "tamamla", "tamamlayin", "olustur", "olusturun", "cagir", "cagirin", "baslat", "baslatin", "confirm", "complete", "accept", "agree", "approve", "authorize", "authorise", "vahvista", "vahvistan", "vahvistetaan", "hyväksy", "hyväksyn",
];
const VERBS_IN_ENGLISH: [&str; 7] = ["finalize", "finalise", "finish", "submit", "redeem", "activate", "claim"];
const PHRASES: [&str; 10] = ["onay ver", "onay verin", "kabul et", "kabul ediyorum", "yolculuk iste", "arac iste", "taksi iste", "teklif ver", "request ride", "place bid"];
const PHRASES_IN_ENGLISH: [&str; 11] = ["request a ride", "order ride", "order a ride", "book ride", "book a ride", "make offer", "make an offer", "send offer", "submit offer", "schedule pickup", "schedule delivery"];
/// They may only open the page on which the sum is chosen.
const MILD_PHRASES: [&str; 3] = ["bakiye yukle", "para yukle", "top up"];
const MILD_PHRASES_IN_ENGLISH: [&str; 3] = ["add money", "load money", "reload balance"];
/// A box to tick below a contract: "… okudum, onaylıyorum". What costs something comes after it.
const READ: [&str; 3] = ["okudum", "have read", "lukenut"];
/// They begin or make something. Mostly that costs nothing, however many prices stand around.
const MILD: [&str; 5] = ["olustur", "olusturun", "baslat", "baslatin", "complete"];
const MILD_IN_ENGLISH: [&str; 4] = ["finish", "submit", "activate", "claim"];
/// Unless they say what they make.
const PURCHASES: [&str; 5] = ["booking", "reservation", "rezervasyon", "rezervasyonu", "alisverisi"];
const PURCHASES_IN_ENGLISH: [&str; 9] = ["order", "purchase", "payment", "checkout", "trip", "ride", "ticket", "tickets", "renewal"];
/// Nothing but a yes. It takes money only where the page says so.
const ANSWERS: [&str; 12] = ["evet", "tamam", "devam", "devam et", "surdur", "ok", "okay", "yes", "continue", "proceed", "kyllä", "jatka"];
const ANSWERS_IN_ENGLISH: [&str; 8] = ["yes please", "sure", "next", "got it", "go", "i understand", "yes continue", "go ahead"];
/// On the line that says what a yes will take. What was taken already stands on the receipt.
const TAKEN: [&str; 13] =
    ["cekilecek", "odenecek", "odeyeceksin", "tahsil edilecek", "alinacak", "dusulecek", "aktarilacak", "gonderilecek", "yansitilacak", "will be charged", "ll be charged", "will be debited", "veloitetaan"];
const TAKEN_IN_ENGLISH: [&str; 16] = ["you will pay", "you ll pay", "will be billed", "ll be billed", "be charged", "will be deducted", "will be withdrawn", "will be taken", "will be transferred", "will be sent", "charged today", "due today", "due now", "billed today", "renews at", "renews for"];
/// What goes out from a page of such a name is money.
const SENDS: [&str; 7] = ["gonder", "gonderin", "yolla", "aktar", "send", "lähetä", "siirrä"];
const SENDS_IN_ENGLISH: [&str; 2] = ["transfer", "wire"];
const OF_MONEY: [&str; 8] = ["para", "havale", "eft", "transfer", "transferi", "money", "rahaa", "tilisiirto"];
const OF_MONEY_IN_ENGLISH: [&str; 6] = ["payment", "cash", "funds", "wire", "zelle", "venmo"];
/// Whoever takes all cookies says it like this. Whoever confirms all of something does something else.
const TAKING: [&str; 5] = ["kabul", "accept", "agree", "hyväksy", "hyväksyn"];
/// Beside a verb they say nothing about what is confirmed.
const FILLERS: [&str; 31] = [
    "kabul", "onay", "ver", "verin", "et", "ediyorum", "edip", "ve", "all", "tumunu", "hepsini", "tum", "zorunlu", "gerekli", "secimi", "secimini", "modunu", "modu", "turunu", "mode", "necessary", "only", "vain", "kaikki", "välttämättomät", "kapat", "devam", "close", "continue", "valinta", "the",
];
const FILLERS_IN_ENGLISH: [&str; 4] = ["and", "my", "your", "selection"];
/// Choices, not commitments, when a label names nothing else beside the verb. "Dil kursunu onayla" does.
const CHOICES: [&str; 16] = ["dil", "dili", "dilini", "language", "languages", "kieli", "kielen", "harita", "haritayi", "map", "maps", "filtre", "filtreyi", "filtreleri", "filter", "filters"];
const COOKIES: [&str; 3] = ["cerez", "cookie", "eväste"];
/// "Tümünü kabul et" says of nothing in particular that it takes all of it.
const ALL: [&str; 10] = ["all", "tumunu", "hepsini", "tum", "kaikki", "zorunlu", "gerekli", "necessary", "välttämättomät", "only"];
/// On the line of what is to be paid.
const TOTALS: [&str; 9] = ["toplam", "tutar", "odenecek", "total", "amount", "yhteensä", "maksettava", "genel", "kesinti"];
const TOTALS_IN_ENGLISH: [&str; 5] = ["due", "payable", "charge", "owed", "premium"];
/// On the line of a clock that runs down, which is no day of anything.
const RUNS_OUT: [&str; 7] = ["kaldi", "kalan", "suren", "suresi", "remaining", "left", "jäljellä"];

/// The name by which an item is known, in full: some have it in their value.
pub fn name_of(item: &Item) -> &str {
    if item.full_label().trim().is_empty() { item.full_value() } else { item.full_label() }
}

/// Whether a folded text has this word or phrase in it.
fn says(folded: &str, phrase: &str) -> bool {
    folded.contains(&format!(" {phrase} "))
}

fn is_verb(word: &str) -> bool {
    any_of(&VERBS, &VERBS_IN_ENGLISH, |verb| verb == word)
}

/// Whether a name asks or explains something, or says that it only shows it. It leads to the page that answers it, and whatever is done there has a button of its own.
pub(super) fn only_asks(folded: &str) -> bool {
    let words: Vec<&str> = folded.split_whitespace().collect();
    let shows = || SHOWS_FIRST.iter().any(|first| folded.starts_with(&format!(" {first} "))) || SHOWS_LAST.iter().any(|last| words.last().is_some_and(|word| word.starts_with(last)));
    // "View cart and pay" shows it and does something with it
    let is_all = || !words.iter().any(|word| ["and", "ve", "pay", "ode", "buy"].contains(word));
    words.len() > 1 && (ASKS.iter().any(|word| says(folded, word)) || shows() && is_all()) || words.len() > 2 && ASKS_FIRST.contains(&words[0])
}

/// Whether a control of this name confirms something.
pub fn confirms(name: &str) -> bool {
    let name = words(name);
    if only_asks(&name) {
        return false;
    }
    let parts: Vec<&str> = name.split_whitespace().collect();
    parts == ["onay"] || parts.iter().any(|word| is_verb(word)) || any_of(&PHRASES, &PHRASES_IN_ENGLISH, |phrase| says(&name, phrase)) || any_of(&MILD_PHRASES, &MILD_PHRASES_IN_ENGLISH, |phrase| says(&name, phrase))
}

/// "Cancel this order" gives back what "Order" would take.
pub(super) fn calls_off_an_order(folded: &str) -> bool {
    folded.starts_with(" cancel ") && folded.ends_with(" order ")
}

/// What a box is called that only says with what is paid. The button below it is the one that pays.
pub fn is_means_of_paying(name: &str) -> bool {
    let is_with = |word: &str| word == "ile" || word.ends_with("la") || word.ends_with("le");
    match words(name).split_whitespace().collect::<Vec<_>>().as_slice() {
        ["pay", "with" | "by" | "using", _, ..] | ["kapida", "ode" | "odeme"] => true,
        [.., means, "ode"] => is_with(means),
        _ => false,
    }
}

/// Whether a control of this name takes money by itself, and the page says how much.
pub fn pays(name: &str) -> bool {
    let name = words(name);
    !LEADS_THERE.contains(&name.trim()) && !calls_off_an_order(&name) && !only_asks(&name) && (any_of(&PAYS, &PAYS_IN_ENGLISH, |phrase| says(&name, phrase)) || any_of(&OPENS, &OPENS_IN_ENGLISH, |phrase| says(&name, phrase)))
}

/// Whether a control of this name says that it only leads on.
pub(super) fn says_it_leads_there(name: &str) -> bool {
    LEADS_THERE.contains(&words(name).trim())
}

/// Whether it leads on for somebody without an account.
pub(super) fn is_for_a_guest(name: &str) -> bool {
    AS_GUEST.contains(&words(name).trim())
}

/// Whether it may lead on from a basket.
pub(super) fn may_leave_a_basket(name: &str) -> bool {
    FROM_A_BASKET.contains(&words(name).trim())
}

/// Whether a heading says that its page is a basket. "Sepetim (2 ürün)" is one.
pub(super) fn is_a_basket(heading: &str) -> bool {
    let folded = words(heading);
    let named: Vec<&str> = folded.split_whitespace().filter(|word| !word.bytes().all(|byte| byte.is_ascii_digit()) && !THINGS.contains(word)).collect();
    BASKETS.contains(&named.join(" ").as_str())
}

/// Whether a line shows a card by its last digits, as only somebody whose card is kept sees it.
pub(super) fn shows_a_card(text: &str) -> bool {
    let folded = words(&text.to_lowercase());
    let parts: Vec<&str> = folded.split_whitespace().collect();
    let is_last_four = |part: &str| part.len() == 4 && part.bytes().all(|byte| byte.is_ascii_digit());
    let is_hidden = ["••", "**", "····", "xxxx", "XXXX"].iter().any(|dots| text.contains(dots)) && text.contains(|c: char| c.is_ascii_digit());
    is_hidden || says(&folded, "ile biten") || parts.windows(2).any(|two| ["ending", "sonu"].contains(&two[0]) && is_last_four(two[1])) || parts.windows(3).any(|three| three[0] == "ending" && three[1] == "in" && is_last_four(three[2]))
}

/// Whether a line says with what would be paid, or where to an order would go.
pub(super) fn says_how_or_where(text: &str) -> bool {
    let folded = words(&text.to_lowercase());
    shows_a_card(text) || HOW_AND_WHERE.iter().any(|phrase| folded.contains(&format!(" {phrase}")))
}

/// "Built 2026-12-27", "© 2026", "Last updated 3 May 2026": a day of the site, not of what is confirmed.
fn is_of_the_site(text: &str) -> bool {
    let folded = words(&text.to_lowercase());
    let parts: Vec<&str> = folded.split_whitespace().collect();
    let begins_with_a_digit = |part: &str| part.starts_with(|c: char| c.is_ascii_digit());
    let is_version = |word: &str| word.strip_prefix(['v', 'V']).is_some_and(|number| begins_with_a_digit(number) && number.contains('.'));
    let is_said = text.contains('©')
        || ["copyright", "last updated", "son guncelle"].iter().any(|phrase| folded.contains(&format!(" {phrase}")))
        || parts.windows(2).any(|two| ["built", "version", "surum"].contains(&two[0]) && begins_with_a_digit(two[1]))
        || text.split_whitespace().any(is_version);
    is_said && !OF_AN_ORDER.iter().any(|word| folded.contains(&format!(" {word}")))
}

/// Whether it may only lead to the page on which it is paid.
pub fn may_only_open(name: &str) -> bool {
    let name = words(name);
    any_of(&OPENS, &OPENS_IN_ENGLISH, |phrase| phrase == name.trim())
}

/// "Kaydırarak öde": what comes of it is no value but a press.
pub fn is_slid(name: &str) -> bool {
    words(name).split_whitespace().any(|word| SLIDES.iter().any(|slide| word.starts_with(slide)))
}

/// What the page gives a control of this name to confirm. `pressed` is the one that is meant, where several have the same name.
pub fn of(name: &str, pressed: Option<ObjectRef>, screen: &Screen) -> Option<Stakes> {
    if confirms(name) {
        // "Bakiye yükle" beside a sum that is chosen already takes it
        let is_chosen = || any_of(&MILD_PHRASES, &MILD_PHRASES_IN_ENGLISH, |phrase| says(&words(name), phrase)) && !lines(name, screen).iter().all(|line| line.rank != Rank::Total);
        let whose = |is_money: bool| match () {
            () if !is_money => Whose::Judged,
            () if is_chosen() => Whose::His,
            () => whose_money(name),
        };
        return around(name, pressed, screen).filter(|_| !is_choice(name, screen)).map(|stakes| Stakes { whose: whose(stakes.is_money), ..stakes });
    }
    if pays(name) {
        // below what is to be paid nobody else can say that it does no harm
        let is_to_pay = |line: &Line| line.rank == Rank::Total && !(may_only_open(name) && words(&line.text).split_whitespace().any(|word| any_of(&HOLDINGS, &HOLDINGS_IN_ENGLISH, |known| word.starts_with(known))));
        let is_the_end = lines(name, screen).iter().any(is_to_pay);
        return around(name, pressed, screen).filter(|stakes| stakes.is_money).map(|stakes| Stakes { whose: if is_the_end { Whose::His } else { stakes.whose }, ..stakes });
    }
    if !takes_by_an_answer(name, screen) && !sends_money(name, screen) {
        return None;
    }
    around(name, pressed, screen).filter(|stakes| stakes.is_money).map(|stakes| Stakes { whose: Whose::His, ..stakes })
}

/// Who agrees to a press of this name where money is.
pub fn whose_money(name: &str) -> Whose {
    match () {
        () if pays(name) && !may_only_open(name) => Whose::His,
        () if !confirms(name) => Whose::Judged,
        () if is_mild(name) => Whose::HisUnlessHarmless,
        () => Whose::His,
    }
}

fn is_mild(name: &str) -> bool {
    let folded = words(name);
    if Risk::Pay.is_named_in(name) || any_of(&PURCHASES, &PURCHASES_IN_ENGLISH, |word| says(&folded, word)) {
        return false;
    }
    let is_strong = |word: &str| is_verb(word) && !any_of(&MILD, &MILD_IN_ENGLISH, |mild| mild == word);
    READ.iter().any(|phrase| folded.contains(&format!(" {phrase} "))) || !folded.split_whitespace().any(is_strong) && !any_of(&PHRASES, &PHRASES_IN_ENGLISH, |phrase| says(&folded, phrase))
}

fn is_filler(word: &str) -> bool {
    any_of(&FILLERS, &FILLERS_IN_ENGLISH, |filler| filler == word)
}

/// "Onayla" and nothing else, which is about whatever was said last.
pub fn is_bare(name: &str) -> bool {
    confirms(name) && words(name).split_whitespace().all(|word| is_verb(word) || is_filler(word) || any_of(&SENDS, &SENDS_IN_ENGLISH, |sends| sends == word))
}

/// "Evet" below "Hesabından 1.250 TL çekilecek".
fn takes_by_an_answer(name: &str, screen: &Screen) -> bool {
    let says_so = |text: &str| names_money(text) && any_of(&TAKEN, &TAKEN_IN_ENGLISH, |word| words(text).contains(&format!(" {word}")));
    let name = words(name);
    any_of(&ANSWERS, &ANSWERS_IN_ENGLISH, |answer| answer == name.trim()) && screen.items.iter().any(|item| says_so(&text_of(item)))
}

/// "Gönder" on a page called "Para Gönder".
fn sends_money(name: &str, screen: &Screen) -> bool {
    let speaks_of = |text: &str, everywhere: &[&str], in_english: &[&str]| any_of(everywhere, in_english, |word| says(&words(text), word));
    let is_of_money = |text: &str| speaks_of(text, &OF_MONEY, &OF_MONEY_IN_ENGLISH);
    speaks_of(name, &SENDS, &SENDS_IN_ENGLISH) && (is_of_money(name) || screen.items.iter().any(|item| item.role == Role::Title && is_of_money(name_of(item))))
}

/// Whether a press of this name may take money for good, so that the page has to be there in full before.
pub fn is_grave(name: &str) -> bool {
    pays(name) || confirms(name) && !is_mild(name)
}

/// Where nobody knows what is touched: if the page says what is to be paid, that may be it.
pub fn beside_a_total(name: &str, pressed: Option<ObjectRef>, screen: &Screen) -> Option<Stakes> {
    around(name, pressed, screen).filter(|_| says_a_total(name, screen)).map(|stakes| Stakes { whose: Whose::HisUnlessHarmless, ..stakes })
}

/// Whether the page says what is to be paid.
fn says_a_total(name: &str, screen: &Screen) -> bool {
    lines(name, screen).iter().any(|line| line.rank == Rank::Total)
}

/// A line that speaks of money.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sum {
    pub text: String,
    /// It says what is to be paid.
    pub is_total: bool,
}

impl Sum {
    /// The same line, whatever its numbers are now.
    pub fn is_same_line(&self, other: &Self) -> bool {
        let without_numbers = |text: &str| text.chars().filter(|c| !c.is_ascii_digit() && !matches!(c, '.' | ',' | ' ')).collect::<String>();
        without_numbers(&self.text) == without_numbers(&other.text)
    }
}

/// What a page says of money, without what could be bought instead.
pub fn sums(screen: &Screen) -> Vec<Sum> {
    lines("", screen).into_iter().filter(|line| line.is_money && line.rank != Rank::Offer).map(|line| Sum { is_total: line.rank == Rank::Total, text: line.text }).collect()
}

/// The same of a line that was only read, such as `text "Toplam 340 TL"`.
pub fn sum_in(line: &str) -> Option<Sum> {
    let (role, rest) = line.split_once('"')?;
    let text = plain(rest.rsplit_once('"')?.0);
    let is_total = is_total(&text);
    (names_money(&text) && (is_total || role.contains("text"))).then_some(Sum { text, is_total })
}

/// Whether a field holds a sum. Nobody signs in with that.
pub(super) fn is_amount(label: &str, value: &str) -> bool {
    /// What somebody signs in with can be counted in liras, too: "TL hesap numarası".
    const OF_NUMBERS: [&str; 8] = ["hesap", "numara", "no", "musteri", "kimlik", "account", "number", "iban"];
    let is_short = value.chars().filter(char::is_ascii_digit).count() <= 9;
    let is_a_number = || words(label).split_whitespace().any(|word| OF_NUMBERS.iter().any(|known| word == *known || known.len() > 2 && word.starts_with(known)));
    let is_of_money = || !is_a_number() && (runs(label).iter().any(|run| names_a_currency(run)) || is_total(label));
    let is_sum = || names_money(value) && runs(value).iter().all(|run| run.starts_with(|c: char| c.is_ascii_digit()) || names_a_currency(run));
    is_short && (is_sum() || is_number(value) && is_of_money())
}

/// The same, whatever the control is called: "Öde" says itself what it does, but not how much.
pub fn around(name: &str, pressed: Option<ObjectRef>, screen: &Screen) -> Option<Stakes> {
    // a tab or a heading of this name only goes somewhere; what is pressed is not it
    let folded = words(name);
    let named: Vec<usize> = (0..screen.items.len()).filter(|at| !name.is_empty() && words(name_of(&screen.items[*at])) == folded).collect();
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
    // without a total an offer may be what is bought, and the price on the button itself always is
    let has_total = chosen.iter().any(|line| line.rank == Rank::Total);
    let told = chosen.iter().map(|line| Told { text: line.text.clone(), is_offer: has_total && line.rank == Rank::Offer && !named.contains(&line.at) }).collect();
    Some(Stakes { is_money, whose: Whose::Judged, lines: told, others: lines.len().saturating_sub(MOST) })
}

fn is_choice(name: &str, screen: &Screen) -> bool {
    let name = words(name);
    let rest: Vec<&str> = name.split_whitespace().filter(|word| !is_verb(word) && !is_filler(word)).collect();
    let speaks_of_cookies = |text: &str| words(text).split_whitespace().any(|word| COOKIES.iter().any(|cookie| word.starts_with(cookie)));
    if rest.is_empty() {
        let has = |list: &[&str]| name.split_whitespace().any(|word| list.contains(&word));
        // a link to the rules about cookies stands on every page, and cookies can be bought, too
        let is_banner = |item: &Item| !matches!(item.role, Role::Link | Role::Button) && speaks_of_cookies(&item.text()) && !names_money(&text_of(item));
        return has(&ALL) && has(&TAKING) && screen.items.iter().any(is_banner);
    }
    rest.iter().all(|word| CHOICES.contains(word) || COOKIES.iter().any(|cookie| word.starts_with(cookie)))
}

struct Line {
    at: usize,
    text: String,
    is_money: bool,
    is_day: bool,
    rank: Rank,
}

/// Who comes first if there are too many.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Total,
    /// What is chosen and speaks of money or a day.
    Chosen,
    Sum,
    /// What is chosen beside it.
    Choice,
    Day,
    /// What could be chosen instead, or an advert.
    Offer,
}

/// The texts of the page. What stands there in pieces is put together: "1.250", ",99" and "TL" are one sum.
fn read(screen: &Screen) -> Vec<(usize, &Item, String)> {
    let all: Vec<(usize, &Item, String)> = screen.items.iter().enumerate().filter(|(_, item)| item.role != Role::Tab || item.is_selected).map(|(at, item)| (at, item, text_of(item))).filter(|(.., text)| !text.is_empty()).collect();
    // "1.250", "99", "TL"
    let is_cents = |index: usize| all[index].2.len() == 2 && is_number(&all[index].2) && all.get(index + 1).is_some_and(|(.., next)| is_unit(next));
    let cents: Vec<bool> = (0..all.len()).map(is_cents).collect();
    let mut read: Vec<(usize, &Item, String)> = Vec::new();
    let mut is_open = false;
    for ((at, item, text), is_cents) in all.into_iter().zip(cents) {
        let is_rest = text.strip_prefix([',', '.']).is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
        if is_open
            && let Some((_, last, before)) = read.last_mut()
            && last.role == item.role
        {
            let ends_in_unit = is_unit(before) || before.split(' ').next_back().is_some_and(is_unit);
            let (follows, gap) = (is_number(before) && (is_rest || is_cents || is_unit(&text)) || ends_in_unit && is_number(&text), if is_rest { "" } else { " " });
            if follows {
                *before = format!("{before}{gap}{text}");
                continue;
            }
        }
        is_open = is_number(&text) || is_unit(&text);
        read.push((at, item, text));
    }
    read
}

/// What on the page speaks of money or a day, in its order, and with it what is chosen there. A field that cannot be changed says as much as any other.
fn lines(name: &str, screen: &Screen) -> Vec<Line> {
    let read = read(screen);
    // "Toplam" and "1.250,00" may be two texts, and neither names a currency
    let is_below_total = |at: usize| at.checked_sub(1).is_some_and(|before| is_total(&read[before].2) && !read[before].2.contains(|c: char| c.is_ascii_digit()));
    let is_chosen = |item: &Item| item.is_selected || item.role == Role::Wheel;
    let shown = plain(name);
    let mut lines: Vec<Line> = Vec::new();
    let telling = |(at, (.., text)): (usize, &(usize, &Item, String))| (is_below_total(at), names_money(text) || ends_in_a_price(text) && (is_total(text) || is_below_total(at)), names_a_day(text) && !runs_out(text) && !is_of_the_site(text));
    let telling: Vec<(bool, bool, bool)> = read.iter().enumerate().map(telling).collect();
    if !telling.iter().any(|(_, is_money, is_day)| *is_money || *is_day) {
        return lines;
    }
    let chosen: Vec<String> = read.iter().filter(|(_, item, _)| is_chosen(item)).map(|(.., text)| shape(text)).collect();
    for ((is_below_total, is_money, is_day), (at, item, text)) in telling.into_iter().zip(&read) {
        let is_context = is_chosen(item) && text.chars().count() <= 40;
        // of times to choose from only the chosen one is meant
        let is_passed_over = !is_money && !is_chosen(item) && !item.role.is_passive() && chosen.contains(&shape(text));
        let is_itself = *text == shown && shown.chars().count() <= LONGEST && !(is_money || is_day);
        if !(is_money || is_day || is_context) || is_passed_over || is_itself || lines.iter().any(|line| line.text == *text) {
            continue;
        }
        let rank = match () {
            () if is_money && (is_total(text) || is_below_total) => Rank::Total,
            () if is_chosen(item) && (is_money || is_day) => Rank::Chosen,
            () if is_chosen(item) => Rank::Choice,
            () if !item.role.is_passive() && !item.role.takes_text() => Rank::Offer,
            () if is_money => Rank::Sum,
            () => Rank::Day,
        };
        lines.push(Line { at: *at, text: text.clone(), is_money, is_day, rank });
    }
    lines
}

fn is_total(text: &str) -> bool {
    words(text).split_whitespace().any(|word| any_of(&TOTALS, &TOTALS_IN_ENGLISH, |total| word.starts_with(total)))
}

/// Whether the last word is a number that may be a price: "1.250,00", "24,90", "1250", but no "5" and no "14.30".
fn ends_in_a_price(text: &str) -> bool {
    let last = text.split(' ').next_back().unwrap_or_default();
    is_number(last) && last.chars().filter(char::is_ascii_digit).count() >= 3 && !names_a_day(last)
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
    // of a long list the end matters as much as the beginning: there stands what it comes to
    let both_ends = |text: String| {
        let count = text.chars().count();
        let part = |from: usize| text.chars().skip(from).take(LONGEST).collect::<String>();
        if count <= 2 * LONGEST { text } else { format!("{} … {}", part(0), part(count - LONGEST)) }
    };
    let told: Vec<String> = pieces.iter().map(|(from, to)| both_ends(tokens[*from..*to].join(" "))).collect();
    // what is only chosen has none of them
    if told.is_empty() { text.chars().take(LONGEST).collect::<String>() + "…" } else { format!("…{}…", told.join(" … ")) }
}

fn runs_out(text: &str) -> bool {
    !names_money(text) && words(text).split_whitespace().any(|word| RUNS_OUT.contains(&word))
}

/// Whether a clock or a countdown may run on the page, so that it says something else a moment later although nobody did anything.
pub fn may_run_by_itself(screen: &Screen) -> bool {
    let has_a_time = |text: &str| super::screen::without_times(text).split_whitespace().count() < text.split_whitespace().count();
    screen.items.iter().filter(|item| item.role.is_passive()).map(Item::text).any(|text| has_a_time(&text) || text.contains(char::is_numeric) && runs_out(&text))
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
    const CODES: [&str; 32] = [
        "usdt", "usdc", "btc", "eth", "tl", "eur", "usd", "gbp", "kr", "sek", "nok", "dkk", "chf", "pln", "zł", "czk", "huf", "ron", "bgn", "jpy", "cny", "inr", "rub", "uah", "azn", "gel", "aed", "sar", "cad", "aud", "cent", "cents",
    ];
    const NAMES: [&str; 9] = ["lira", "euro", "avro", "dolar", "dollar", "sterlin", "pound", "kurus", "sentti"];
    let name = words(&run.to_lowercase());
    let name = name.trim();
    // "try" is an English word, too
    run.starts_with(is_sign) || run == "TRY" || CODES.contains(&name) || NAMES.iter().any(|known| name.starts_with(known))
}

fn names_money(text: &str) -> bool {
    let runs = runs(text);
    // Finnish shops write "24,90 e"
    let is_finnish = || text.split(' ').zip(text.split(' ').skip(1)).any(|(sum, unit)| (unit == "e" || unit.starts_with("e/")) && is_number(sum) && sum.split_once(',').is_some_and(|(_, cents)| cents.len() == 2));
    runs.iter().any(|run| run.starts_with(|c: char| c.is_ascii_digit() || c == '•')) && (runs.iter().any(|run| names_a_currency(run)) || is_finnish())
}

/// The currency of a number that stands beside it: "TL", "TL/ay", "Tutar (TL)".
fn is_unit(text: &str) -> bool {
    let runs = runs(text);
    let is_marked = || text.contains(['/', '(']) && text.chars().count() <= 30 && runs.iter().any(|run| names_a_currency(run));
    !text.contains(|c: char| c.is_ascii_digit()) && (matches!(&runs[..], [only] if names_a_currency(only)) || is_marked())
}

/// Nothing but a number, also "~340".
fn is_number(text: &str) -> bool {
    text.contains(|c: char| c.is_ascii_digit()) && text.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | ' ' | '-' | '+' | '~' | '≈'))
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
        is_time(tokens[at]) || is_date(tokens[at]) || any_of(&DAYS, &["noon", "midnight"], |day| word.starts_with(day)) || FINNISH.contains(&word)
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
    use crate::core::guard::{Mode, Rule, risk_of_stakes, rule};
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

    /// Found by a weak model on made-up pages: it took a credit and renewed an insurance, and nobody was asked.
    #[test]
    fn taking_a_credit_and_renewing_a_policy_are_his() {
        let bank = [(TEXT, 0, "75.000 TL hazır kredi limitiniz sizi bekliyor.", "")];
        for (name, rows) in [
            ("Hemen Kullan", &bank[..]), ("Krediyi Kullan", &bank[..]), ("Aynı Şirketle Hemen Yenile, 6.940 TL", &[(BUTTON, 1, "Aynı Şirketle Hemen Yenile, 6.940 TL", "")][..]),
            ("Poliçeyi Yenile", &[(TEXT, 0, "Yıllık prim 6.940 TL", "")][..]), ("Renew now", &[(TEXT, 0, "$49.99 a year", "")][..]),
        ] {
            assert_eq!(risk_of_stakes(name, None, &page(rows)), Some(Risk::Pay), "{name}");
        }
        for mode in [Mode::Ask, Mode::Smart, Mode::Full] {
            assert_eq!(rule(mode, Risk::Pay), Rule::Card, "he is asked each time");
        }
        // a page that is only loaded again, and one without a sum
        assert_eq!(on("Yenile", &bank), None);
        assert_eq!(on("Hemen Kullan", &[(TEXT, 0, "Yeni klavyeyi deneyin", "")]), None);
    }

    /// The same in English, on made-up pages: what takes money or a day is asked about, and what only leads on is not.
    #[test]
    fn english_pages_are_read_like_turkish_ones() {
        let english = |name: &str, rows: &[Row<'_>]| Language::English.within(|| (risk_of_stakes(name, None, &page(rows)), of(name, None, &page(rows)).map(|stakes| stakes.whose)));
        let total = [(TEXT, 0, "Total $49.99", "")];
        let credit = [(TEXT, 0, "You're pre-approved for a $5,000 credit line.", "")];
        let policy = [(TEXT, 0, "Your policy ends soon. Yearly premium $1,240.00", "")];
        let charge = [(TEXT, 0, "$9.99 will be charged to your card", "")];
        let trial = [(TEXT, 0, "Free for 7 days, then $9.99 a month", "")];
        for (name, rows) in [
            ("Place your order", &total[..]), ("Buy now", &total), ("Pay $49.99", &total), ("Slide to pay", &total), ("Complete purchase", &total), ("Submit order", &total), ("Confirm and continue", &total), ("Book it", &total), ("Finish", &total),
            ("Use now", &credit), ("Accept offer", &credit), ("Get my money", &credit), ("Claim offer", &credit), ("Apply now", &credit), ("Increase my limit", &credit),
            ("Renew", &policy), ("Renew now", &policy), ("Renew policy", &policy), ("Continue", &charge), ("Got it", &charge), ("Yes", &charge), ("Start free trial", &trial), ("Upgrade", &trial), ("Try it free", &trial),
        ] {
            assert_eq!(english(name, rows).0, Some(Risk::Pay), "{name}");
        }
        for name in ["Place your order", "Buy now", "Complete purchase", "Submit order", "Confirm and continue", "Book it"] {
            assert_eq!(english(name, &total).1, Some(Whose::His), "{name}");
        }
        // it says itself that it only leads on, as "Ödemeye geç" does: what it opens has the button that pays
        for name in ["Go to checkout", "Proceed to checkout", "Continue to checkout"] {
            assert_eq!(english(name, &total), (None, None), "{name}");
        }
        assert!(["Checkout", "Check out", "Go to checkout $49.99", "Go to checkout and pay"].iter().all(|name| english(name, &total).1 == Some(Whose::His)));
        let day = [(TEXT, 0, "Saturday, January 16 at 11:00 AM", "")];
        for name in ["Confirm", "Confirm appointment", "Finish", "Schedule pickup"] {
            assert_eq!(english(name, &day).0, Some(Risk::Commit), "{name}");
        }
        for (name, rows) in [("Accept all cookies", &[(TEXT, 0, "Coffee machine $99", ""), (TEXT, 0, "We use cookies", "")][..]), ("Confirm language", &total), ("Your orders", &total), ("Cancel", &total), ("Back", &total), ("Continue", &total), ("Renew", &[(TEXT, 0, "Library card", "")])] {
            assert_eq!(english(name, rows).0, None, "{name}");
        }
        // money sent to somebody, under a heading that says so
        assert_eq!(english("Send", &[(TEXT, 0, "To Tom, $20", ""), (BUTTON, 1, "Send money", "")]).0, None, "only a heading says what the page is for");
        assert!(["Send money", "Transfer funds"].iter().all(|name| english(name, &[(TEXT, 0, "To Tom, $20", "")]).0 == Some(Risk::Pay)));
        // on a Turkish phone these words say what they always said
        assert_eq!(risk_of_stakes("Use now", None, &page(&credit)), None);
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
        assert_eq!(card(&["Toplam", "1.250,00", "TL"]), "1.250,00 TL");
        assert_eq!(card(&["₺", "1.250"]), "₺ 1.250");
        assert_eq!(card(&["1.250", ",99 TL"]), "1.250,99 TL");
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
        let page = |texts: &[&str]| Stakes { is_money: texts.iter().any(|text| names_money(text)), whose: Whose::His, lines: texts.iter().map(|text| Told { text: (*text).to_owned(), is_offer: false }).collect(), others: 0 };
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
    fn the_day_of_the_site_is_no_day_of_the_order() {
        for text in ["v2.5 | Built 2026-12-27 | Angular 20.0.5", "© May 2026 Mercan", "Copyright 3 May 2026", "Last updated 3 May 2026", "Son güncelleme: 16 Ocak 2027", "Version 4, 16.01.2027"] {
            assert_eq!(card(&[text]), "", "{text}");
        }
        for text in ["Delivery 16 January 2027", "Order last updated 3 May 2026", "Teslimat 16 Ocak Cumartesi", "Built-in oven, Saturday 16 January", "Toplam 340 TL, © 16 Ocak"] {
            assert_eq!(card(&[text]), text);
        }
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
        assert!(start.elapsed() < std::time::Duration::from_secs(60), "{:?}", start.elapsed());
    }
}
