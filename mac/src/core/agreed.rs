//! "Faturayı öde" and the page "Emin misin?" that comes of it are one payment and one question. His yes to the first holds for the second only if
//! that page says nothing new: another receiver, the next bill, "her ay" and a day in words have no number that would tell them apart.

use std::collections::HashSet;

use super::guard::words;
use super::screen::Screen;
use super::stakes::{self, Amount};
use crate::ax::ObjectRef;

/// What a page says that only asks whether he is sure, whatever it is about.
const ONLY_ASKING: [&str; 44] = [
    "emin", "misin", "misiniz", "bu", "islem", "islemi", "geri", "alinamaz", "devam", "etmek", "istiyor", "istediginden", "istediginizden", "musun", "musunuz", "hesabindan", "hesabinizdan", "kartindan", "kartinizdan", "odenecek", "cekilecek",
    "tutar", "toplam", "odeme", "odemeyi", "onay", "onayla", "vazgec", "hayir", "kapat", "are", "you", "sure", "this", "cannot", "be", "undone", "cancel", "confirm", "no", "close", "back", "from", "your",
];

/// The page on which he said yes to one sum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agreed {
    /// The one sum on his card.
    amount: Amount,
    /// The lines that spoke of money there.
    lines: HashSet<String>,
    words: HashSet<String>,
    /// Everything that stood there, by its name.
    there: Vec<(ObjectRef, String)>,
}

impl Agreed {
    /// None if the card named no sum, or more than one: then nobody knows which of them he meant.
    pub fn to(card: &str, screen: &Screen) -> Option<Self> {
        let mut amounts = stakes::amounts(card);
        let amount = amounts.pop().filter(|_| amounts.is_empty())?;
        let lines = stakes::sums(screen).into_iter().map(|sum| sum.text).collect();
        Some(Self { amount, lines, words: spoken(screen), there: screen.items.iter().map(|item| (item.object, words(stakes::name_of(item)))).collect() })
    }

    /// Whether a page only asks once more about the same. It is a new one, or a sheet over the old one, and then the control came on top of what was there
    /// before: the second "Onayla" of a list is another payment, and so is the one that took the place of the first.
    pub fn is_asked_again(&self, control: &str, pressed: Option<ObjectRef>, is_new_page: bool, screen: &Screen) -> bool {
        let name = words(control);
        let before = self.there.iter().filter(|(_, there)| *there == name).count();
        let came = || screen.items.iter().filter(|item| words(stakes::name_of(item)) == name).count() > before && pressed.is_some_and(|pressed| self.there.iter().all(|(object, _)| *object != pressed));
        let is_new = is_new_page || before == 0 || came();
        // what stands on the control itself is what it takes
        let is_on_it = control.split_whitespace().filter(|word| word.contains(|c: char| c.is_ascii_digit())).all(|word| stakes::number_of(word) == self.amount.number) && stakes::amounts(control).iter().all(|amount| *amount == self.amount);
        // the number of an account stood on his page, too. There it is no sum, and must not become one on the next
        let is_same = |sum: &stakes::Sum| match &stakes::amounts(&sum.text)[..] {
            [] => !sum.is_total || self.lines.contains(&sum.text),
            amounts => amounts.iter().all(|amount| *amount == self.amount),
        };
        let is_same_sum = stakes::sums(screen).iter().all(is_same);
        is_new && is_on_it && is_same_sum && spoken(screen).iter().all(|word| self.words.contains(word) || ONLY_ASKING.contains(&word.as_str()))
    }
}

/// Every word of a page, whatever it stands on. Numbers stay as they are written.
fn spoken(screen: &Screen) -> HashSet<String> {
    let texts = screen.items.iter().flat_map(|item| [item.full_label(), item.full_value()]);
    let word = |word: &str| {
        let bare = word.trim_matches(|c: char| !c.is_alphanumeric() && !stakes::is_sign(c));
        if bare.contains(char::is_numeric) { bare.to_owned() } else { words(&bare.to_lowercase()).trim().to_owned() }
    };
    texts.flat_map(str::split_whitespace).map(word).filter(|word| !word.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::screen::tests::page;

    fn on(texts: &[&str]) -> Screen {
        page(&texts.iter().map(|text| (48, 0, *text, "")).collect::<Vec<_>>())
    }

    #[test]
    fn a_page_that_says_nothing_new_is_no_second_question() {
        let bill = on(&["Elektrik Faturası", "Annem", "Fatura tutarı: 486,20 TL", "Ödenecek hesap: Vadesiz TL, 4471", "Faturayı Öde"]);
        let yes = Agreed::to("Faturayı Öde · Fatura tutarı: 486,20 TL · Ödenecek hesap: Vadesiz TL, 4471", &bill).expect("one sum");
        for same in [&["Emin misin?", "Bu işlem geri alınamaz.", "Onayla", "Vazgeç"][..], &["Elektrik, Annem, 486,20 TL hesabınızdan ödenecek.", "Onayla"], &["Are you sure?", "Cancel"]] {
            assert!(yes.is_asked_again("Onayla", None, true, &on(same)), "{same:?}");
        }
        for new in [
            &["Sıradaki fatura", "Su Faturası", "486,20 TL"][..], &["Veli Deneme", "486,20 TL ödenecek"], &["İptal edene kadar her ay 486,20 TL çekilecek"], &["486,20 TL ödenecek", "12 taksit, vade farkı %4"], &["Yerine Pazar 11:00", "486,20 TL"], &["486,20 EUR çekilecek"], &["4.862,00 TL ödenecek"],
            &["$486,20 ödenecek"],
        ] {
            assert!(!yes.is_asked_again("Onayla", None, true, &on(new)), "{new:?}");
        }
        // the number of his account stood there, and is no sum
        for new in [&["4471 TL ödenecek"][..], &["4471", "TL"], &["Tutar: 4471"], &["486,20 TL", "Toplam 4471 TL"]] {
            assert!(!yes.is_asked_again("Onayla", None, true, &on(new)), "{new:?}");
        }
        let with_account = on(&["Elektrik Faturası", "Annem", "Fatura tutarı: 486,20 TL", "Ödenecek hesap: Vadesiz TL, 4471", "Elektrik, Annem, 486,20 TL hesabınızdan ödenecek.", "Onayla"]);
        assert!(yes.is_asked_again("Onayla", None, false, &with_account), "the same bill is one question");
        // over the page itself
        let sheet = on(&["Elektrik Faturası", "Annem", "Fatura tutarı: 486,20 TL", "Faturayı Öde", "486,20 TL hesabınızdan ödenecek.", "Onayla"]);
        assert!(yes.is_asked_again("Onayla", None, false, &sheet) && !yes.is_asked_again("Faturayı Öde", None, false, &sheet));
    }

    #[test]
    fn two_sums_or_none_are_no_yes_to_one() {
        let screen = on(&["Dönem borcu"]);
        assert_eq!(Agreed::to("Öde · Asgari ödeme 500 TL · Dönem borcu 12.000 TL", &screen), None);
        assert_eq!(Agreed::to("Siparişlerim", &screen), None);
        assert!(Agreed::to("Öde · Toplam 500 TL · Ödenecek tutar 500 TL", &screen).is_some());
    }
}
