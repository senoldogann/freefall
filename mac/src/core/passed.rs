//! Sums that were on the page and cannot be seen at the button any more: they were scrolled away, or a page that only asks "Emin misin?" came over
//! them.

use super::screen::Screen;
use super::stakes::{self, Sum};

/// So many of them stand on a card, the last ones: that is what the page came to.
const MOST: usize = 3;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Passed {
    sums: Vec<Sum>,
    /// They stood on the page before this one.
    is_before: bool,
    /// This page is what came of the last press, and nothing was pressed on it yet.
    pub is_fresh: bool,
    /// Something was pressed since they were read, and that may have changed them.
    pub may_be_old: bool,
    /// Whoever thinks was told that, and has pressed again without reading them anew.
    pub is_told: bool,
    /// The page was left at its top before it had time to say what it costs.
    pub is_hurried: bool,
    /// The page on which something was pressed last. What came of it is known only when somebody looks for the next thing.
    left: Option<Left>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Left {
    texts: Vec<String>,
    sums: Vec<Sum>,
}

impl Passed {
    /// Of a page that was just opened.
    pub fn opened() -> Self {
        Self { is_fresh: true, ..Self::default() }
    }

    /// Whether nobody has read the page yet that came of the last press.
    pub fn is_unread(&self) -> bool {
        self.left.is_some()
    }

    /// Before the page is scrolled on. `read`: what was read further down without looking at it page by page. `is_hurried`: something
    /// was opened or pressed only just now.
    pub fn scrolled(self, screen: &Screen, read: &[String], is_hurried: bool) -> Self {
        let turned = self.turned(screen);
        let found: Vec<Sum> = stakes::sums(screen).into_iter().chain(read.iter().filter_map(|line| stakes::sum_in(line))).collect();
        let is_hurried = found.is_empty() && (is_hurried && turned.is_fresh || turned.is_hurried);
        if turned.is_before {
            return if found.is_empty() { Self { is_hurried, ..turned } } else { Self { sums: joined(Vec::new(), found), ..Self::default() } };
        }
        Self { may_be_old: turned.may_be_old && found.is_empty(), is_told: turned.is_told && found.is_empty(), sums: joined(turned.sums, found), is_hurried, ..turned }
    }

    /// Before something is pressed.
    pub fn pressed(self, screen: &Screen) -> Self {
        let turned = self.turned(screen);
        Self { left: Some(Left { texts: texts(screen), sums: stakes::sums(screen) }), ..turned }
    }

    /// With what came of the last press: the same page, or another one.
    pub fn turned(self, screen: &Screen) -> Self {
        let now = texts(screen);
        let Some(left) = self.left.clone().filter(|_| !now.is_empty()) else { return self };
        let kept = left.texts.iter().filter(|text| now.contains(text)).count();
        if kept * 3 > left.texts.len() {
            // a form that becomes its own question keeps most of its lines, but not the sum that was written into it
            return Self { left: None, is_fresh: false, may_be_old: !self.sums.is_empty() && !self.is_before, sums: joined(self.sums, left.sums), ..self };
        }
        let older = if self.is_before { Vec::new() } else { self.sums };
        Self { sums: joined(older, left.sums), is_before: true, is_fresh: true, ..Self::default() }
    }

    /// Those that a control may take, beside what stands on the page at hand. `is_payment`: its name alone says that it pays.
    pub fn taken_by(&self, name: &str, is_payment: bool, screen: &Screen) -> Vec<String> {
        let Self { sums, is_before, .. } = self.clone().turned(screen);
        let visible = stakes::sums(screen);
        let is_told = match is_before {
            // "E-postayı onayla" on the next page is about something else
            true => !visible.iter().any(|sum| sum.is_total) && (is_payment || stakes::is_bare(name)),
            false => is_payment || stakes::confirms(name),
        };
        if !is_told {
            return Vec::new();
        }
        let hidden = || sums.iter().filter(|sum| !visible.iter().any(|other| other.is_same_line(sum)));
        let totals: Vec<&Sum> = hidden().filter(|sum| sum.is_total).collect();
        let told = if totals.is_empty() && visible.is_empty() { hidden().collect() } else { totals };
        told[told.len().saturating_sub(MOST)..].iter().map(|sum| sum.text.clone()).collect()
    }
}

fn texts(screen: &Screen) -> Vec<String> {
    screen.items.iter().map(|item| item.text().trim().to_owned()).filter(|text| !text.is_empty()).collect()
}

/// A line that was read again with another number in it is the newer one.
fn joined(older: Vec<Sum>, newer: Vec<Sum>) -> Vec<Sum> {
    let kept = older.into_iter().filter(|sum| !newer.iter().any(|other| other.is_same_line(sum))).collect::<Vec<_>>();
    kept.into_iter().chain(newer).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::screen::tests::page;

    fn on(texts: &[&str]) -> Screen {
        page(&texts.iter().map(|text| (48, 0, *text, "")).collect::<Vec<_>>())
    }

    #[test]
    fn a_total_that_was_scrolled_away_belongs_to_the_button() {
        let passed = Passed::default().scrolled(&on(&["Sepet", "Ödenecek tutar 1.250 TL", "Kazak 900 TL"]), &[], false);
        let end = on(&["Madde 1", "Madde 2"]);
        assert_eq!(passed.taken_by("Onayla", false, &end), ["Ödenecek tutar 1.250 TL"]);
        assert_eq!(passed.taken_by("Öde", true, &end), ["Ödenecek tutar 1.250 TL"]);
        assert!(passed.taken_by("Madde 2", false, &end).is_empty());
        // another total by the button does not hide it, and the same line read again does
        assert_eq!(passed.taken_by("Onayla", false, &on(&["Toplam kazancın 50 TL"])), ["Ödenecek tutar 1.250 TL"]);
        assert!(passed.taken_by("Onayla", false, &on(&["Ödenecek tutar 9.250 TL"])).is_empty());
        assert_eq!(passed.scrolled(&on(&["Ödenecek tutar 9.250 TL"]), &[], false).taken_by("Onayla", false, &end), ["Ödenecek tutar 9.250 TL"]);
        // without a word for a total it is told only where nothing else is
        let bare = Passed::default().scrolled(&on(&["1.250 TL"]), &[], false);
        assert_eq!((bare.taken_by("Onayla", false, &end).len(), bare.taken_by("Onayla", false, &on(&["340 TL"])).len()), (1, 0));
        let read = Passed::default().scrolled(&on(&["Sepet"]), &["text \"Toplam 340 TL\"".to_owned()], false);
        assert_eq!(read.taken_by("Onayla", false, &end), ["Toplam 340 TL"]);
    }

    /// The bank asks "Onayla ve Gönder" without the sum (an invented one in tests/life/para.txt did).
    #[test]
    fn a_sum_that_was_written_is_not_forgotten_when_the_form_becomes_a_question() {
        let form = page(&[(48, 0, "Para Gönder", ""), (48, 0, "Alıcı", "Deniz Örnek"), (48, 0, "Günlük kalan sınır", "100.000 TL"), (49, 0, "Tutar", "18500"), (9, 1, "Devam", "")]);
        let same = page(&[(48, 0, "Para Gönder", ""), (48, 0, "Alıcı", "Deniz Örnek"), (48, 0, "Günlük kalan sınır", "100.000 TL"), (9, 1, "Onayla ve Gönder", "")]);
        let other = on(&["Son adım", "Gönderilen para geri alınamaz.", "Hesabında 40.000 TL var", "Onayla ve Gönder"]);
        for (question, is_fresh) in [(same, false), (other, true)] {
            let passed = Passed::default().pressed(&form).turned(&question);
            assert_eq!(passed.taken_by("Onayla ve Gönder", false, &question), ["Tutar: 18500"]);
            assert_eq!((passed.is_fresh, passed.may_be_old), (is_fresh, false));
            // a box that is ticked on it does not make it new again
            assert!(!passed.pressed(&question).turned(&question).is_fresh);
        }
    }

    #[test]
    fn a_page_that_only_asks_takes_what_the_one_before_it_said() {
        let basket = on(&["Sepet", "Toplam 1.250 TL", "Alışverişi bitir"]);
        let pressed = Passed::default().pressed(&basket);
        let sure = on(&["Emin misin?", "Bu işlem geri alınamaz.", "Onayla"]);
        assert_eq!(pressed.taken_by("Onayla", false, &sure), ["Toplam 1.250 TL"]);
        assert!(pressed.taken_by("E-postayı onayla", false, &sure).is_empty());
        assert!(pressed.clone().pressed(&sure).taken_by("Onayla", false, &on(&["Profil", "Bildirimler"])).is_empty(), "two pages later it is over");
        // the same page after a press may have another total
        let scrolled = Passed::default().scrolled(&basket, &[], false);
        let (end, ticked) = (on(&["Hızlı teslimat", "Onayla", "Madde 9"]), on(&["Hızlı teslimat", "Onayla", "Madde 9", "Seçildi"]));
        assert!(!scrolled.may_be_old && scrolled.clone().pressed(&end).pressed(&ticked).may_be_old);
        assert!(!scrolled.pressed(&end).scrolled(&basket, &[], false).may_be_old);
    }
}
