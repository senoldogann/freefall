//! What was on the page and cannot be seen at the button any more: it was scrolled away, or a page that only asks "Emin misin?" came over it. Sums,
//! its heading, the site, and whether it says with what would be paid.

use super::guard;
use super::screen::{Item, Role, Screen};
use super::stakes::{self, Sum};
use super::vault;
use crate::ax::ObjectRef;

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
    page: Page,
}

/// What is known of the page at hand, also of what cannot be seen of it any more.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Page {
    heading: Option<Heading>,
    /// All that were on it.
    titles: Vec<String>,
    /// Only of a page in a browser.
    site: Option<String>,
    shows_a_card: bool,
    /// It says with what would be paid, or where to an order would go.
    says_how_or_where: bool,
    /// Some of it went by without being read.
    has_gap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Heading {
    /// 1 is the highest. A title of an app says none and counts as that.
    level: u8,
    text: String,
}

impl Heading {
    fn of(item: &Item) -> Self {
        Self { level: item.value.parse().unwrap_or(1), text: item.label.clone() }
    }

    /// The same of a line that was only read, such as `title "Payment" = 3`.
    fn read(line: &str) -> Option<Self> {
        let (label, rest) = line.strip_prefix("title \"")?.rsplit_once('"')?;
        let level = rest.trim_start_matches(" = ").split(',').next().unwrap_or_default().parse().unwrap_or(1);
        Some(Self { level, text: label.to_owned() })
    }
}

fn titles(screen: &Screen) -> impl Iterator<Item = &Item> {
    screen.items.iter().filter(|item| item.role == Role::Title && !item.label.is_empty())
}

impl Page {
    /// With what stands on the screen, and what was read further down.
    fn noted(mut self, screen: &Screen, read: &[String]) -> Self {
        let texts = || screen.items.iter().map(Item::text).chain(read.iter().cloned());
        self.shows_a_card |= screen.has_masked_number || texts().any(|text| stakes::shows_a_card(&text));
        self.says_how_or_where |= self.shows_a_card || texts().any(|text| stakes::says_how_or_where(&text));
        for heading in titles(screen).map(Heading::of).chain(read.iter().filter_map(|line| Heading::read(line))) {
            if !self.titles.contains(&heading.text) {
                self.titles.push(heading.text.clone());
            }
            // of two as high the first is the page's: the others stand further down
            if self.heading.as_ref().is_none_or(|known| heading.level < known.level) {
                self.heading = Some(heading);
            }
        }
        if guard::is_browser(&screen.bundle_id) {
            // while the keyboard hides the address the last one of this page counts
            self.site = vault::site_as_shown(screen).or(self.site);
        }
        self
    }

    /// The heading that names the page over what is pressed.
    fn named(&self, screen: &Screen, before: Option<&Screen>, button: Option<ObjectRef>) -> Option<Heading> {
        let line = button.and_then(|button| screen.items.iter().find(|item| item.object == button)).map(|item| item.frame.center().1);
        let is_below = |item: &Item| line.is_some_and(|line| item.frame.center().1 > line);
        let is_new = |item: &&Item| before.is_some_and(|before| before.items.iter().all(|old| old.object != item.object));
        let above = || titles(screen).filter(|item| !is_below(item));
        let highest = |headings: &mut dyn Iterator<Item = &Item>| headings.map(Heading::of).min_by_key(|heading| heading.level);
        // of two pages that can be read at once, because one slides over the other, the new one is meant
        let new = highest(&mut above().filter(is_new));
        let kept = self.heading.clone().filter(|kept| titles(screen).all(|item| !(is_below(item) && item.label == kept.text)));
        match (kept, new.clone().or_else(|| highest(&mut above()))) {
            (Some(kept), Some(seen)) if kept.level < seen.level || kept.level == seen.level && new.is_none() => Some(kept),
            (kept, seen) => seen.or(kept),
        }
    }

    /// Its own heading says so, and nothing as high beside it says something else.
    fn is_a_basket(&self, screen: &Screen, before: Option<&Screen>, button: ObjectRef) -> bool {
        let Some(heading) = self.named(screen, before, Some(button)) else { return false };
        let line = screen.items.iter().find(|item| item.object == button).map_or(0.0, |item| item.frame.center().1);
        let says_otherwise = |item: &Item| item.frame.center().1 < line && Heading::of(item).level <= heading.level && !stakes::is_a_basket(&item.label);
        stakes::is_a_basket(&heading.text) && !titles(screen).any(says_otherwise)
    }

    /// After a press that left most of the page. Where its heading is gone and a title is there that was never on it, this is another page.
    fn renewed(mut self, screen: &Screen) -> Self {
        let is_gone = self.heading.as_ref().is_some_and(|known| titles(screen).all(|item| item.label != known.text));
        if is_gone && titles(screen).any(|item| !self.titles.contains(&item.label)) {
            self.heading = titles(screen).map(Heading::of).min_by_key(|heading| heading.level);
        }
        self
    }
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

    /// Whether anything on this page, or on the one before, said a sum.
    pub fn has_sums(&self) -> bool {
        !self.sums.is_empty()
    }

    /// Whether nobody has read the page yet that came of the last press.
    pub fn is_unread(&self) -> bool {
        self.left.is_some()
    }

    /// Before the page is scrolled on. `read`: what was read further down without looking at it page by page. `is_hurried`: something
    /// was opened or pressed only just now.
    pub fn scrolled(self, screen: &Screen, read: &[String], is_hurried: bool) -> Self {
        let turned = self.turned(screen);
        let turned = Self { page: turned.page.clone().noted(screen, read), ..turned };
        let found: Vec<Sum> = stakes::sums(screen).into_iter().chain(read.iter().filter_map(|line| stakes::sum_in(line))).collect();
        let is_hurried = found.is_empty() && (is_hurried && turned.is_fresh || turned.is_hurried);
        if turned.is_before {
            return if found.is_empty() { Self { is_hurried, ..turned } } else { Self { sums: joined(Vec::new(), found), page: turned.page, ..Self::default() } };
        }
        Self { may_be_old: turned.may_be_old && found.is_empty(), is_told: turned.is_told && found.is_empty(), sums: joined(turned.sums, found), is_hurried, ..turned }
    }

    /// Before something is pressed.
    pub fn pressed(self, screen: &Screen) -> Self {
        let turned = self.turned(screen);
        let turned = Self { page: turned.page.clone().noted(screen, &[]), ..turned };
        Self { left: Some(Left { texts: texts(screen), sums: stakes::sums(screen) }), ..turned }
    }

    /// With what came of the last press: the same page, or another one.
    pub fn turned(self, screen: &Screen) -> Self {
        let now = texts(screen);
        let Some(left) = self.left.clone().filter(|_| !now.is_empty()) else { return self };
        let kept = left.texts.iter().filter(|text| now.contains(text)).count();
        if kept * 3 > left.texts.len() {
            // a form that becomes its own question keeps most of its lines, but not the sum that was written into it
            return Self { left: None, is_fresh: false, may_be_old: !self.sums.is_empty() && !self.is_before, sums: joined(self.sums, left.sums), page: self.page.renewed(screen), ..self };
        }
        let older = if self.is_before { Vec::new() } else { self.sums };
        Self { sums: joined(older, left.sums), is_before: true, is_fresh: true, ..Self::default() }
    }

    /// Some of the page went by without being read.
    pub fn skipped(mut self) -> Self {
        self.page.has_gap = true;
        self
    }

    /// The heading of the page, also when it was scrolled away. `before`: the page that this one still slides over. `button`: what is
    /// pressed; what stands below it never names the page.
    pub fn heading(&self, screen: &Screen, before: Option<&Screen>, button: Option<ObjectRef>) -> String {
        let Self { page, .. } = self.clone().turned(screen);
        page.named(screen, before, button).map(|heading| heading.text).unwrap_or_default()
    }

    /// The site, where this is a page in a browser that has shown it.
    pub fn site(&self, screen: &Screen) -> Option<String> {
        self.clone().turned(screen).page.noted(screen, &[]).site
    }

    /// Whether pressing this only leads to the pages behind a basket, where the button that takes the order asks.
    pub fn leads_there(&self, name: &str, screen: &Screen, before: Option<&Screen>, button: ObjectRef) -> bool {
        let turned = self.clone().turned(screen);
        let page = turned.page.noted(screen, &[]);
        if stakes::says_it_leads_there(name) {
            return true;
        }
        if stakes::is_for_a_guest(name) {
            // a guest has no card that is kept
            return !page.shows_a_card;
        }
        // an app knows its owner's card and address, may take the order at this very button, and its basket need not say so
        let is_on_the_web = guard::is_browser(&screen.bundle_id);
        let is_whole = !screen.is_loading && !turned.is_hurried && !page.has_gap;
        stakes::may_leave_a_basket(name) && is_on_the_web && is_whole && !page.says_how_or_where && page.is_a_basket(screen, before, button)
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

/// What stands on the page. The bars of a browser are the same around all of them.
fn texts(screen: &Screen) -> Vec<String> {
    let has_web = screen.items.iter().any(|item| item.is_web);
    screen.items.iter().filter(|item| item.is_web || !has_web).map(|item| item.text().trim().to_owned()).filter(|text| !text.is_empty()).collect()
}

/// A line that was read again with another number in it is the newer one.
fn joined(older: Vec<Sum>, newer: Vec<Sum>) -> Vec<Sum> {
    let kept = older.into_iter().filter(|sum| !newer.iter().any(|other| other.is_same_line(sum))).collect::<Vec<_>>();
    kept.into_iter().chain(newer).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ax::traits;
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

    const TITLE: u64 = crate::ax::traits::HEADER;

    /// A page in Safari: texts, titles with their level, and buttons, one below the other.
    fn web(rows: &[(&str, &str)]) -> Screen {
        let rows: Vec<(i64, u64, &str, &str)> = rows
            .iter()
            .map(|(role, label)| match *role {
                "h1" => (48, TITLE, *label, "1"),
                "h2" => (48, TITLE, *label, "2"),
                "h3" => (48, TITLE, *label, "3"),
                "button" => (9, 1, *label, ""),
                _ => (48, 0, *label, ""),
            })
            .collect();
        Screen { bundle_id: "com.apple.mobilesafari".to_owned(), app: "Safari".to_owned(), ..page(&rows) }
    }

    fn button(screen: &Screen, name: &str) -> ObjectRef {
        screen.items.iter().find(|item| item.role == Role::Button && item.label == name).expect("the button").object
    }

    fn leads(passed: &Passed, screen: &Screen, name: &str) -> bool {
        passed.leads_there(name, screen, None, button(screen, name))
    }

    #[test]
    fn from_a_basket_to_the_pages_behind_it_nothing_is_asked() {
        for (heading, name) in [("Shopping cart", "Checkout"), ("Your basket", "Check out"), ("Bag", "Checkout"), ("Sepetim", "Sepeti onayla"), ("Sepetim (2 ürün)", "Alışverişi tamamla")] {
            let basket = web(&[("h1", heading), ("text", "Sub-Total: 148.00"), ("text", "Shipping: (calculated during checkout)"), ("button", name), ("h3", "Information"), ("text", "Shipping & Returns"), ("text", "Gift Cards"), ("text", "Addresses")]);
            assert!(leads(&Passed::default(), &basket, name), "{heading}, {name}");
        }
        for name in ["Checkout as Guest", "Check out as guest", "Guest checkout", "Continue as guest", "Üye olmadan devam et", "Misafir olarak devam et", "Go to checkout", "Proceed to checkout"] {
            let sign_in = web(&[("h1", "Welcome, Please Sign In!"), ("button", name), ("text", "We accept Visa and PayPal")]);
            assert!(leads(&Passed::default(), &sign_in, name), "{name}");
        }
    }

    /// Each of these would be let through by somebody who only looks at the name, at the heading or at what can be seen.
    #[test]
    fn where_the_press_may_take_the_order_it_is_asked_as_before() {
        let asks = |rows: &[(&'static str, &'static str)], name: &str| {
            let screen = web(rows);
            assert!(!leads(&Passed::default(), &screen, name), "{rows:?}");
        };
        // everything on one side
        asks(&[("h1", "Shopping cart"), ("text", "Shipping address: Testikatu 5"), ("text", "Total 148.00"), ("button", "Checkout")], "Checkout");
        asks(&[("h1", "Sepetim"), ("text", "Teslimat Adresi"), ("text", "Toplam 340 TL"), ("button", "Sepeti onayla")], "Sepeti onayla");
        // a card further down
        asks(&[("h1", "Shopping cart"), ("button", "Checkout"), ("text", "Visa ending 4412")], "Checkout");
        asks(&[("h1", "Sepetim"), ("button", "Alışverişi tamamla"), ("text", "4412 ile biten kartın")], "Alışverişi tamamla");
        // an app of a shop, whose basket says nothing of the card it keeps
        let app = Screen { bundle_id: "com.example.shop".to_owned(), app: "Mercan".to_owned(), ..web(&[("h1", "Sepetim"), ("text", "Toplam 340 TL"), ("button", "Sepeti onayla")]) };
        assert!(!leads(&Passed::default(), &app, "Sepeti onayla"));
        // a shop that keeps card and address
        asks(&[("h1", "Sepetim"), ("text", "Kayıtlı kartım •••• 4412"), ("button", "Alışverişi tamamla")], "Alışverişi tamamla");
        asks(&[("h1", "Cart"), ("text", "Deliver to Home"), ("button", "Checkout")], "Checkout");
        // other ways to pay
        for how in ["PayPal", "Cash on delivery", "Kapıda ödeme", "Faturaya yansıt", "Havale ile", "Pay by invoice", "Bank transfer"] {
            asks(&[("h1", "Basket"), ("text", how), ("button", "Checkout")], "Checkout");
        }
        // it takes the order at once
        asks(&[("h1", "Shopping cart"), ("button", "Buy now")], "Buy now");
        asks(&[("h1", "Sepetim"), ("button", "Siparişi ver")], "Siparişi ver");
        asks(&[("h1", "Shopping cart"), ("button", "Checkout $49.99")], "Checkout $49.99");
        // it only calls itself a basket in a text, or lower than its heading
        asks(&[("text", "Shopping cart"), ("button", "Checkout")], "Checkout");
        asks(&[("h1", "Review your order"), ("text", "Your cart"), ("button", "Checkout")], "Checkout");
        asks(&[("h1", "Payment"), ("h2", "Shopping cart"), ("button", "Checkout")], "Checkout");
        asks(&[("h1", "Sepetim"), ("h1", "Ödeme"), ("button", "Sepeti onayla")], "Sepeti onayla");
        // a button that says it is for a guest, on a page that shows a card
        asks(&[("h1", "Payment"), ("text", "Visa ending 4412"), ("button", "Checkout as guest")], "Checkout as guest");
        asks(&[("h1", "Ödeme"), ("text", "**** **** **** 4412"), ("button", "Üye olmadan devam et")], "Üye olmadan devam et");
    }

    #[test]
    fn what_was_scrolled_away_or_not_read_counts_as_well() {
        let top = web(&[("h1", "Shopping cart"), ("text", "Fiction"), ("button", "Update")]);
        let end = web(&[("text", "Sub-Total: 148.00"), ("button", "Checkout"), ("h3", "Information")]);
        let seen = Passed::default().scrolled(&top, &[], false);
        assert!(leads(&seen, &end, "Checkout"));
        // without the heading it is no basket that anybody knows of
        assert!(!leads(&Passed::default(), &end, "Checkout"));
        let with_card = web(&[("h1", "Shopping cart"), ("text", "Visa ending 4412")]);
        assert!(!leads(&Passed::default().scrolled(&with_card, &[], false), &end, "Checkout"));
        let read = |line: &str| seen.clone().scrolled(&top, &[line.to_owned()], false);
        assert!(!leads(&read("text \"Deliver to Ada, Testikatu 5\""), &end, "Checkout"));
        assert!(!leads(&seen.clone().skipped(), &end, "Checkout"), "some of it went by unread");
        let cart = web(&[("h1", "Cart"), ("button", "Checkout")]);
        assert!(leads(&Passed::opened(), &cart, "Checkout"));
        assert!(!leads(&Passed::opened().scrolled(&cart, &[], true), &cart, "Checkout"), "left before it was read");
        assert!(!leads(&seen, &Screen { is_loading: true, ..end.clone() }, "Checkout"), "not all there yet");
        // a list of what is chosen there is the same page, and what it said stays
        let pressed = Passed::default().scrolled(&with_card, &[], false).pressed(&top);
        assert!(!leads(&pressed, &top.clone(), "Update"));
        // the next page shares the header and the footer, and has a heading of its own
        let header = [("text", "Demo Web Shop"), ("text", "Register"), ("text", "Log in"), ("text", "Books")];
        let on = |rows: &[(&'static str, &'static str)]| web(&[&header[..], rows].concat());
        let basket = on(&[("h1", "Shopping cart"), ("button", "Checkout")]);
        let next = on(&[("h1", "Review your order"), ("button", "Checkout")]);
        assert!(!leads(&Passed::default().pressed(&basket), &next, "Checkout"));
        // also where that one is lower, and on the same page a press keeps it though it cannot be seen
        let lower = on(&[("h2", "Review your order"), ("button", "Checkout")]);
        assert!(!leads(&Passed::default().pressed(&basket), &lower, "Checkout"));
        let below = on(&[("h3", "Estimate shipping"), ("button", "Checkout")]);
        assert!(leads(&Passed::default().scrolled(&basket, &[], false).pressed(&below), &below, "Checkout"));
    }

    #[test]
    fn the_heading_is_that_of_the_page() {
        let top = web(&[("h1", "Shopping cart"), ("text", "Fiction")]);
        let end = web(&[("h2", "Estimate shipping"), ("button", "Checkout"), ("h3", "Information")]);
        let checkout = button(&end, "Checkout");
        let seen = Passed::default().scrolled(&top, &[], false);
        assert_eq!(seen.heading(&end, None, Some(checkout)), "Shopping cart");
        assert_eq!(seen.heading(&end, None, None), "Shopping cart", "the highest wins");
        // below the button nothing names the page, and the highest above it does
        assert_eq!(Passed::default().heading(&web(&[("button", "Checkout"), ("h3", "Information")]), None, None), "Information");
        let only_below = web(&[("button", "Checkout"), ("h3", "Information")]);
        assert_eq!(Passed::default().heading(&only_below, None, Some(button(&only_below, "Checkout"))), "");
        assert_eq!(Passed::default().heading(&web(&[("h3", "Payment method"), ("h1", "Payment")]), None, None), "Payment");
        // another page has its own
        let other = web(&[("h1", "Payment"), ("button", "Confirm")]);
        assert_eq!(seen.clone().pressed(&end).heading(&other, None, None), "Payment");
    }

    /// Safari has five things of its own on every page, and of two short ones they were more than a third: the second passed for the first, and "Confirm" was not pressed, because the total
    /// might have been another one by then (2026-12-31).
    #[test]
    fn the_bars_of_a_browser_do_not_make_one_page_of_two() {
        let in_safari = |rows: &[&str]| {
            let mut screen = page(&rows.iter().map(|row| (48, traits::TEXT | traits::WEB, *row, "")).collect::<Vec<_>>());
            screen.items.extend(page(&[(9, 1, "Geri", ""), (9, 1, "Sayfa Menüsü", ""), (9, 1, "Adres", "mercan.example"), (9, 1, "yenile", ""), (9, 1, "Sekmeler", "")]).items);
            screen
        };
        let (sign_in, last) = (in_safari(&["Welcome, Please Sign In!", "Checkout as Guest", "Email", "Log in"]), in_safari(&["Confirm order", "Cash On Delivery", "Order total: 148.00", "Confirm"]));
        assert!(Passed::default().pressed(&sign_in).turned(&last).is_fresh);
        assert!(!Passed::default().pressed(&sign_in).turned(&in_safari(&["Welcome, Please Sign In!", "Checkout as Guest", "Email", "Log in", "Enter your email"])).is_fresh);
    }

    #[test]
    fn the_site_is_what_the_browser_says_and_not_the_page() {
        let bar = |label: &str, value: &str| {
            let mut screen = web(&[("h1", "Payment"), ("text", "tuzak.example")]);
            screen.items.extend(page(&[(49, 0, label, value)]).items);
            screen
        };
        let open = bar("Address", "\u{200e}practicesoftwaretesting.com");
        let seen = Passed::default().pressed(&open);
        assert_eq!(seen.site(&open).as_deref(), Some("practicesoftwaretesting.com"));
        // the keyboard hides it
        let hidden = web(&[("h1", "Payment"), ("text", "tuzak.example")]);
        assert_eq!(seen.site(&hidden).as_deref(), Some("practicesoftwaretesting.com"));
        assert_eq!(Passed::default().site(&hidden), None);
        assert_eq!(Passed::default().site(&bar("Adres", "güvenli değil, \u{200e}mercan.example")).as_deref(), Some("güvenli değil, mercan.example"));
        assert_eq!(Passed::default().site(&bar("Address", "Not Secure, \u{200e}mercan.example")).as_deref(), Some("Not Secure, mercan.example"));
        assert_eq!(Passed::default().site(&bar("Adres, Güvenli Değil", "mercan.example")).as_deref(), Some("güvenli değil, mercan.example"));
        // a search is no site, and an app of a shop is no browser
        assert_eq!(Passed::default().site(&bar("Address", "mercan kahve")), None);
        assert_eq!(Passed::default().site(&Screen { bundle_id: "com.example.shop".to_owned(), ..open }), None);
    }
}
