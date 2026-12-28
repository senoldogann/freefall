//! What counts as seen when somebody says that something was done.

use super::screen::{Item, Role, Screen};
use super::words::fold;

/// Words with which a message says about itself that it did not get through.
const UNSENT: [&str; 6] = [" taslak ", " draft ", " gonderilemedi ", " iletilmedi ", " gonderilmedi ", " not delivered "];

/// With which an app says that something did not work.
const FAILED: [&str; 17] = [
    " iletilmedi ", " gonderilmedi ", " basarisiz ", " hata olustu ", " sorun olustu ", " tekrar deneyin ", " lutfen baska ", " not delivered ", " failed ", " couldn t ", " could not ", " try again ", " no longer available ",
    " choose another ", " doldu ", " tukendi ", " musait degil ",
];
/// The end of "could not be done": "gönderilemedi", "alınamadı".
const COULD_NOT: [&str; 2] = ["emedi", "amadi"];

/// Where things are kept for a while after somebody has thrown them away. A search finds them there, too.
const BINS: [&str; 5] = [" son silinenler ", " son silinen ", " cop kutusu ", " recently deleted ", " trash "];

fn is_thrown_away(item: &Item) -> bool {
    item.text().split(',').any(|part| BINS.contains(&fold(part).as_str()))
}

fn mentions(item: &Item, text: &str) -> bool {
    let (wanted, said) = (fold(text), fold(&item.text()));
    // "Anne" is "Annem" in the list of chats, but 15 is not 150
    let has_ending = wanted.trim_end().ends_with(char::is_alphabetic);
    !wanted.trim().is_empty() && said.contains(if has_ending { wanted.trim_end() } else { &wanted })
}

fn says(item: &Item, text: &str) -> bool {
    let said = fold(&item.text());
    mentions(item, text) && !UNSENT.iter().any(|word| said.contains(word)) && !is_thrown_away(item)
}

/// Whether a text can be read on the page. What stands in a field may not be saved or sent yet, so it does not count.
pub fn shows(screen: &Screen, text: &str) -> bool {
    screen.items.iter().any(|item| !item.role.takes_text() && !is_found_nothing(screen, item) && says(item, text))
}

/// The same where the thing itself was opened: what stands in the fields of a saved note is the note. A search field only
/// repeats what somebody looked for.
pub fn holds(screen: &Screen, text: &str) -> bool {
    screen.items.iter().any(|item| item.role != Role::Search && !is_found_nothing(screen, item) && says(item, text))
}

/// Whether something of this name is a thing on the page and not only spoken of there: "Bunları da sevebilirsin: Süt" is no milk, nor is
/// "Süt ürünleri" or "Süt tükendi".
pub fn lists(screen: &Screen, name: &str) -> bool {
    let is_it = |item: &Item| fold(&item.text()).strip_prefix(&fold(name)).is_some_and(|rest| rest.is_empty() || rest.starts_with(|sign: char| sign.is_ascii_digit()));
    screen.items.iter().any(|item| item.role != Role::Search && !is_found_nothing(screen, item) && !is_thrown_away(item) && is_it(item))
}

/// How much of something, as recipes and lists have it. Anything else behind a name, such as a time, a day or a sum of money, belongs to it.
const MEASURES: [&str; 27] = [
    "adet", "tane", "gr", "gram", "kg", "kilo", "ml", "lt", "litre", "paket", "kutu", "sise", "kavanoz", "kasik", "kasig", "bardak", "bardag", "fincan", "dis", "demet", "dilim", "bas", "avuc", "tutam", "tbsp", "tsp", "cup",
];

/// "Zeytinyağı" of "Zeytinyağı, 2 yemek kaşığı": the list of another app may have a bottle of it.
pub fn without_amount(text: &str) -> &str {
    let Some((name, amount)) = text.split_once(',') else { return text };
    let amount_words = fold(amount);
    let words: Vec<&str> = amount_words.split_whitespace().collect();
    let is_measure = |word: &str| MEASURES.iter().any(|measure| word == *measure || (measure.len() > 3 && word.starts_with(measure)));
    // one number and one measure, "2 yemek kaşığı", and nothing behind them: "2 adet, 15:00" says more than how much
    let is_number = |word: &str| word.chars().all(|sign| sign.is_ascii_digit());
    let is_amount = !amount.contains([',', ':', '.']) && words.first().is_some_and(|word| is_number(word)) && words.iter().filter(|word| is_number(word)).count() == 1 && words.last().is_some_and(|word| is_measure(word));
    if is_amount && !name.contains(|sign: char| sign.is_ascii_digit()) { name } else { text }
}

/// With which a search says that there is nothing: "“süt” için sonuç yok" names what is not there.
const NOTHING: [&str; 7] = [" sonuc yok ", " bulunamadi ", " bulamadik ", " sonuc bulunamadi ", " no results ", " nothing found ", " ei tuloksia "];

/// Whether the search on this page has come to its end without a result.
pub fn finds_nothing(screen: &Screen) -> bool {
    screen.items.iter().any(|item| is_found_nothing(screen, item))
}

fn is_found_nothing(screen: &Screen, item: &Item) -> bool {
    let is_search = screen.items.iter().any(|field| field.role == Role::Search && !field.value.is_empty());
    let said = fold(&item.text());
    is_search && item.role.is_passive() && NOTHING.iter().any(|words| said.contains(words))
}

/// What the app's own search tells about something that was deleted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Search {
    /// The app says that it finds nothing.
    Nothing,
    /// All that can be seen of what it finds was thrown away.
    ThrownAway,
    /// Neither of them, or it is still looking.
    Open,
}

pub fn search(screen: &Screen, text: &str) -> Search {
    let is_asked = |item: &Item| item.role == Role::Search && fold(item.full_value()) == fold(text);
    if !screen.items.iter().any(is_asked) || holds(screen, text) {
        Search::Open
    } else if finds_nothing(screen) {
        Search::Nothing
    } else if screen.items.iter().any(|item| is_thrown_away(item) && mentions(item, text)) {
        Search::ThrownAway
    } else {
        Search::Open
    }
}

/// Whether somebody wants it out of the bin as well.
pub fn is_about_a_bin(goal: &str) -> bool {
    let goal = fold(goal);
    BINS.iter().any(|bin| goal.contains(bin.trim_end())) || goal.contains(" kalici")
}

/// Whether all of this is said about the same thing: in one row, or on a page with its name as the heading. In a list of
/// chats the name of one and the message to another prove nothing.
fn is_together(screen: &Screen, texts: &[String]) -> bool {
    let is_heading = |name: &String| screen.items.iter().any(|item| item.role == Role::Title && says(item, name));
    let is_said_in = |item: &Item| !is_found_nothing(screen, item) && texts.iter().all(|text| says(item, text));
    texts.len() < 2 || screen.items.iter().any(is_said_in) || texts.first().is_some_and(is_heading)
}

/// Whether what was to be sent still stands in the field it was written into. The name of the person or thing, which comes
/// first, may stand there afterwards, too.
pub fn is_left(screen: &Screen, texts: &[String]) -> bool {
    texts.iter().skip(1).any(|text| screen.items.iter().any(|item| item.role == Role::Field && says(item, text)))
}

/// Whether somebody who says that something can be seen here has really read it: every word of his has to stand on the page.
pub fn is_quote(screen: &Screen, quote: &str, may_be_in_field: bool) -> bool {
    let is_readable = |item: &&Item| item.role != Role::Search && !is_found_nothing(screen, item) && (may_be_in_field || !item.role.takes_text());
    let readable = screen.items.iter().filter(is_readable);
    is_read_in(&readable.map(Item::text).collect::<Vec<_>>(), quote)
}

fn is_read_in(texts: &[String], quote: &str) -> bool {
    let (page, quote) = (fold(&texts.join(" . ")), fold(quote));
    let says_something = quote.split_whitespace().any(|word| word.chars().count() > 2);
    says_something && quote.split_whitespace().all(|word| page.contains(&format!(" {word} "))) && !UNSENT.iter().any(|word| quote.contains(word))
}

/// What the app says on a page and was not there before.
pub fn new_words(screen: &Screen, before: &[String]) -> Vec<String> {
    let words = screen.items.iter().filter(|item| item.role.is_passive()).map(|item| item.text().trim().to_owned());
    words.filter(|text| !text.is_empty() && !before.contains(text)).collect()
}

/// Whether something on the page says that it did not work, and did not say so before. What he wrote himself may speak of failures, too: `written`.
pub fn says_it_failed(screen: &Screen, before: &[String], written: &[String]) -> bool {
    new_words(screen, before).iter().any(|text| is_failure(text, written))
}

/// What an app has said that did not work, and what it went on offering on the same page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    pub said: String,
    pub offers: Vec<String>,
}

impl Rejection {
    /// Whether this is gone, and did not only fail once: "bir sorun oluştu, tekrar deneyin" beside a time that can still be chosen says nothing.
    pub fn is_of(&self, what: &str) -> bool {
        let names = |text: &String| fold(text).contains(&fold(what));
        names(&self.said) && !self.offers.iter().any(names)
    }
}

/// What can be chosen or pressed on a page.
pub fn offers(screen: &Screen) -> Vec<String> {
    screen.items.iter().filter(|item| item.is_enabled && !item.role.is_passive() && !item.role.takes_text()).map(Item::text).collect()
}

/// What the app says that did not work, and did not say before.
pub fn failures(screen: &Screen, before: &[String], written: &[String]) -> Vec<String> {
    new_words(screen, before).into_iter().filter(|text| is_failure(text, written)).collect()
}

fn is_failure(text: &str, written: &[String]) -> bool {
    let text = fold(text);
    let is_his = written.iter().map(|own| fold(own)).any(|own| !own.trim().is_empty() && text.contains(&own));
    !is_his && (FAILED.iter().any(|word| text.contains(word)) || text.split_whitespace().any(|word| COULD_NOT.iter().any(|end| word.ends_with(end))))
}

/// What stands in the fields of a page.
pub fn in_fields(screen: &Screen) -> Vec<String> {
    screen.items.iter().filter(|item| item.role == Role::Field && !item.value.is_empty()).map(|item| item.full_value().to_owned()).collect()
}

/// Whether the app has said this after a press, and nothing of a failure. `written`: what he wrote then, one text after another. Only whole texts count: "was not paused" must not be quoted as "was paused".
pub fn is_from(said: &[String], quote: &str, written: &str) -> bool {
    let texts = said.iter().map(|text| fold(text)).filter(|text| text.split_whitespace().any(|word| word.chars().count() > 2));
    let mut texts: Vec<String> = texts.collect();
    // a short one may stand inside a long one
    texts.sort_by_key(|text| std::cmp::Reverse(text.len()));
    let quote = fold(quote);
    let left = texts.iter().fold(quote.clone(), |left, text| left.replacen(text.as_str(), " ", 1));
    left != quote && left.trim().is_empty() && !said.iter().any(|text| is_failure(text, &written.split(" · ").map(str::to_owned).collect::<Vec<_>>()))
}

/// Whether the page alone would pass for proof that all of this is there, said about the same thing, and nothing of that.
pub fn is_shown(screen: &Screen, there: &[String], gone: &[String]) -> bool {
    let is_there = there.iter().all(|text| shows(screen, text)) && is_together(screen, there);
    !(there.is_empty() && gone.is_empty()) && is_there && !gone.iter().any(|text| holds(screen, text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::screen::tests::page;

    #[test]
    fn the_name_of_one_and_the_time_of_another_prove_nothing() {
        let texts = |list: &[&str]| list.iter().map(|text| (*text).to_owned()).collect::<Vec<_>>();
        let is_there = |screen: &Screen, list: &[&str]| is_shown(screen, &texts(list), &[]);
        let list = page(&[(48, 0, "Sohbetler", ""), (9, 1, "Ali, Tamam, dün", ""), (9, 1, "Ayşe, Toplantı iptal, 15:00", "")]);
        assert!(!is_there(&list, &["Ali", "Toplantı iptal"]) && is_there(&list, &["Ayşe", "Toplantı iptal"]) && is_there(&list, &["Ali"]));
        let chat = |field: &str| page(&[(48, 1 << 16, "Ali", ""), (48, 0, "Toplantı iptal, 14:02", ""), (49, 0, "Mesaj", field)]);
        assert!(is_there(&chat(""), &["Ali", "Toplantı iptal"]));
        // an older message has the same words, while the new one was not sent
        let is_left = |field: &str| is_left(&chat(field), &texts(&["Ali", "Toplantı iptal"]));
        assert!(is_left("Toplantı iptal") && !is_left("") && !is_left("Ali"));
    }

    #[test]
    fn a_long_text_is_read_to_its_end() {
        let long = format!("Toplantı. {} Yeri Kauppakatu 12", "Bilgisayarını yanına al. ".repeat(6));
        let note = page(&[(48, 1 << 16, "Not", ""), (52, 0, "Metin", &long)]);
        assert!(note.items[1].value.chars().count() < 90 && holds(&note, "Kauppakatu 12") && is_quote(&note, "Yeri Kauppakatu 12", true));
    }

    #[test]
    fn what_was_only_written_was_not_sent() {
        let chat = |bubble: &str, field: &str| page(&[(48, 1 << 16, "Ali", ""), (48, 0, bubble, ""), (49, 0, "Mesaj", field)]);
        let texts = |list: &[&str]| list.iter().map(|text| (*text).to_owned()).collect::<Vec<_>>();
        assert!(is_shown(&chat("Geç kalacağım, 14:02", ""), &texts(&["Ali", "geç kalacağım"]), &[]));
        for (bubble, field) in [("Neredesin?", "geç kalacağım"), ("Taslak: geç kalacağım", ""), ("Geç kalacağım, İletilmedi", ""), ("Vazgeç kalacağım", "")] {
            assert!(!shows(&chat(bubble, field), "geç kalacağım"), "{bubble}, {field}");
        }
        let screen = chat("Annem, saat 15:00'te", "");
        assert!(shows(&screen, "Anne") && shows(&screen, "15:00") && !shows(&screen, "15:0") && !shows(&screen, "nnem"));
        assert!(holds(&chat("Neredesin?", "geç kalacağım"), "geç kalacağım"));
        assert!(!is_shown(&chat("", ""), &[], &texts(&["Ali"])) && is_shown(&chat("", ""), &[], &texts(&["Ayşe"])));
        // a quote counts if it was read and not made up
        let sent = chat("Geç kalacağım, 14:02", "yarın");
        assert!(is_quote(&sent, "Geç kalacağım, 14:02", false) && is_quote(&sent, "yarın", true));
        for quote in ["Geç kalacağım, 14:05", "yarın", "", "14", "Mesaj gönderildi"] {
            assert!(!is_quote(&sent, quote, false), "{quote}");
        }
        assert!(!is_quote(&chat("Geç kalacağım, İletilmedi", ""), "Geç kalacağım, İletilmedi", false));
        // that somebody looked for it does not mean that it is there
        let asked = page(&[(45, 0, "Arayın", "süt"), (48, 0, "Sonuç Yok", "")]);
        assert!(!holds(&asked, "süt") && is_shown(&asked, &[], &texts(&["süt"])) && !is_quote(&asked, "süt", true));
        let nothing = page(&[(45, 0, "Arayın", "süt"), (48, 0, "“süt” için sonuç yok", "")]);
        assert!(is_shown(&nothing, &[], &texts(&["süt"])));
        // nor was it written because a search for it found nothing
        assert!(!is_shown(&nothing, &texts(&["süt"]), &[]) && !shows(&nothing, "süt") && !is_quote(&nothing, "süt", true));
        // but somebody may have written the same words
        let chat_says = page(&[(48, 0, "Ali", ""), (48, 0, "Süt için sonuç yok", "")]);
        assert!(holds(&chat_says, "süt"));
        // what lies in the bin is found for weeks, and says where it is
        let found = |row: &str| page(&[(45, 0, "Arayın", "süt"), (48, 1 << 16, "En İyi Eşleşenler", "1 Tane Bulundu"), (9, 1, row, "")]);
        let (bin, list) = (found("süt, değişiklik: 05:12, iki litre, Son Silinenler"), found("süt, değişiklik: 05:12, iki litre, Notlar"));
        assert_eq!((search(&bin, "süt"), search(&nothing, "süt"), shows(&bin, "süt")), (Search::ThrownAway, Search::Nothing, false));
        assert_eq!([search(&list, "süt"), search(&nothing, "ekmek"), search(&chat_says, "süt")], [Search::Open; 3]);
        assert!(is_about_a_bin("süt notunu Son Silinenler'den de sil") && !is_about_a_bin("süt notunu sil"));
        let failed = chat("İleti gönderilemedi, sunucu yanıt vermedi", "");
        assert!(says_it_failed(&failed, &[], &[]) && !says_it_failed(&failed, &new_words(&failed, &[]), &[]) && !says_it_failed(&sent, &[], &[]));
        assert!(is_from(&texts(&["Randevun alındı", "Onay SMS'i gönderildi"]), "Randevun alındı", "") && !is_from(&texts(&["Geliyorum, Gönderiliyor", "Geliyorum, İletilmedi"]), "Geliyorum", ""));
        // his own words may speak of failures
        let own = "Sınavda başarısız oldum".to_owned();
        let bubble = chat("Sen: Sınavda başarısız oldum, 14:02", "");
        assert!(says_it_failed(&bubble, &[], &[]) && !says_it_failed(&bubble, &[], std::slice::from_ref(&own)));
        assert!(is_from(&texts(&["Sen: Sınavda başarısız oldum"]), "Sen: Sınavda başarısız oldum", &own));
        let order = texts(&["Siparişin alındı", "Sipariş no 88412", "Your plan was not paused"]);
        assert!(is_from(&order, "Siparişin alındı, Sipariş no 88412", "") && is_from(&order, "Sipariş no 88412", ""));
        for quote in ["Your plan was paused", "Siparişin 88412", "alındı", ""] {
            assert!(!is_from(&order, quote, ""), "{quote}");
        }
        // no text at all proves nothing
        assert!(!is_shown(&chat("", ""), &[], &[]) && !shows(&chat("", ""), " "));
    }

    #[test]
    fn an_app_says_in_many_words_that_it_did_not_work() {
        let fails = |text: &str| says_it_failed(&page(&[(48, 0, text, "")]), &[], &[]);
        for text in ["13:30 az önce başka bir hastaya verildi. Lütfen başka bir saat seç.", "Ödeme alınamadı", "Randevu oluşturulamadı.", "Bir sorun oluştu, tekrar deneyin", "This time is no longer available", "Please try again later", "15:00 az önce doldu", "Bu saat artık müsait değil", "Kontenjan tükendi"] {
            assert!(fails(text), "{text}");
        }
        for text in ["Randevun alındı", "13:30, Dt. Selin Uyar", "Sipariş verildi", "Başka bir randevu al", "Onay SMS'i gönderildi", "Adana'da hava", "Doluluk oranı yüzde 40"] {
            assert!(!fails(text), "{text}");
        }
    }

    #[test]
    fn a_thing_is_listed_only_under_its_own_name() {
        let row = |text: &str| page(&[(48, 0, text, "")]);
        for text in ["Süt", "Süt, 1 litre", "süt 2 paket"] {
            assert!(lists(&row(text), "Süt"), "{text}");
        }
        for text in ["Süt ürünleri", "Süt tükendi", "Süt için sonuç yok", "Süt, 1 litre, Son Silinenler", "Sütlaç, 1 kase", "Bunları da sevebilirsin: Süt"] {
            assert!(!lists(&row(text), "Süt"), "{text}");
        }
    }

    /// Something went wrong once, and the time can still be chosen: then it is tried again and not given up for a later one.
    #[test]
    fn what_an_app_still_offers_is_not_gone() {
        let refusal = |offers: &[&str]| Rejection { said: "13:30 alınamadı, tekrar deneyin".into(), offers: offers.iter().map(|offer| (*offer).to_owned()).collect() };
        assert!(refusal(&["14:15", "Onayla"]).is_of("13:30") && !refusal(&["13:30", "14:15"]).is_of("13:30") && !refusal(&[]).is_of("14:15"));
        // what he looked for himself is offered by nobody
        let page = page(&[(45, 0, "Ara", "13:30"), (49, 0, "Not", "13:30"), (9, 0, "14:15", ""), (48, 0, "13:30 az önce doldu", "")]);
        assert_eq!(offers(&page).iter().map(|offer| offer.trim()).collect::<Vec<_>>(), ["14:15"]);
    }
}
