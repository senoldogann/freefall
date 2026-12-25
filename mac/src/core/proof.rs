//! What counts as seen when somebody says that something was done.

use super::screen::{Item, Role, Screen};
use super::words::fold;

/// Words with which a message says about itself that it did not get through.
const UNSENT: [&str; 6] = [" taslak ", " draft ", " gonderilemedi ", " iletilmedi ", " gonderilmedi ", " not delivered "];

fn says(item: &Item, text: &str) -> bool {
    let (wanted, said) = (fold(text), fold(&item.text()));
    // "Anne" is "Annem" in the list of chats, but 15 is not 150
    let has_ending = wanted.trim_end().ends_with(char::is_alphabetic);
    let is_said = said.contains(if has_ending { wanted.trim_end() } else { &wanted });
    !wanted.trim().is_empty() && is_said && !UNSENT.iter().any(|word| said.contains(word))
}

/// Whether a text can be read on the page. What stands in a field may not be saved or sent yet, so it does not count.
pub fn shows(screen: &Screen, text: &str) -> bool {
    screen.items.iter().any(|item| !item.role.takes_text() && says(item, text))
}

/// The same where the thing itself was opened: what stands in the fields of a saved note is the note. A search field only
/// repeats what somebody looked for.
pub fn holds(screen: &Screen, text: &str) -> bool {
    screen.items.iter().any(|item| item.role != Role::Search && !is_found_nothing(screen, item) && says(item, text))
}

/// With which a search says that there is nothing: "“süt” için sonuç yok" names what is not there.
const NOTHING: [&str; 6] = [" sonuc yok ", " bulunamadi ", " sonuc bulunamadi ", " no results ", " nothing found ", " ei tuloksia "];

fn is_found_nothing(screen: &Screen, item: &Item) -> bool {
    let is_search = screen.items.iter().any(|field| field.role == Role::Search && !field.value.is_empty());
    let said = fold(&item.text());
    is_search && item.role.is_passive() && NOTHING.iter().any(|words| said.contains(words))
}

/// Whether all of this is said about the same thing: in one row, or on a page with its name as the heading. In a list of
/// chats the name of one and the message to another prove nothing.
fn is_together(screen: &Screen, texts: &[String]) -> bool {
    let is_heading = |name: &String| screen.items.iter().any(|item| item.role == Role::Title && says(item, name));
    texts.len() < 2 || screen.items.iter().any(|item| texts.iter().all(|text| says(item, text))) || texts.first().is_some_and(is_heading)
}

/// Whether what was to be sent still stands in the field it was written into. The name of the person or thing, which comes
/// first, may stand there afterwards, too.
pub fn is_left(screen: &Screen, texts: &[String]) -> bool {
    texts.iter().skip(1).any(|text| screen.items.iter().any(|item| item.role == Role::Field && says(item, text)))
}

/// Whether somebody who says that something can be seen here has really read it: every word of his has to stand on the page.
pub fn is_quote(screen: &Screen, quote: &str, may_be_in_field: bool) -> bool {
    let readable = screen.items.iter().filter(|item| item.role != Role::Search && (may_be_in_field || !item.role.takes_text()));
    let page = fold(&readable.map(Item::text).collect::<Vec<_>>().join(" . "));
    let quote = fold(quote);
    let says_something = quote.split_whitespace().any(|word| word.chars().count() > 2);
    says_something && quote.split_whitespace().all(|word| page.contains(&format!(" {word} "))) && !UNSENT.iter().any(|word| quote.contains(word))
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
    use crate::core::screen::tests::page as page_of;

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
        let page = chat("Annem, saat 15:00'te", "");
        assert!(shows(&page, "Anne") && shows(&page, "15:00") && !shows(&page, "15:0") && !shows(&page, "nnem"));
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
        let search = page_of(&[(45, 0, "Arayın", "süt"), (48, 0, "Sonuç Yok", "")]);
        assert!(!holds(&search, "süt") && is_shown(&search, &[], &texts(&["süt"])) && !is_quote(&search, "süt", true));
        let nothing = page_of(&[(45, 0, "Arayın", "süt"), (48, 0, "“süt” için sonuç yok", "")]);
        assert!(is_shown(&nothing, &[], &texts(&["süt"])));
        // but somebody may have written the same words
        let chat_says = page_of(&[(48, 0, "Ali", ""), (48, 0, "Süt için sonuç yok", "")]);
        assert!(holds(&chat_says, "süt"));
        // no text at all proves nothing
        assert!(!is_shown(&chat("", ""), &[], &[]) && !shows(&chat("", ""), " "));
    }
}
