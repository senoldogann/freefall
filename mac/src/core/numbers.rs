//! An account number that nobody may read can still be put where it belongs. Whoever reads the page keeps the whole number and hands out its mask and a
//! handle for it (`core::conceal`). Whoever thinks writes the mask, and the phone that has the number puts it in its place. Here is what the one who writes
//! knows of it: never the number, and nothing once the request is over.

use serde::{Deserialize, Serialize};

use super::guard;
use super::screen::{HOME_SCREEN, Item, Screen};
use super::vault;
use super::words::fold;

/// A site as a browser's address field shows it, or an app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// "https:mercan.example" or "app:fi.mercan".
    key: String,
    /// What the owner reads: the site, or the name of the app.
    pub name: String,
}

/// An account number as it was seen on one page. The number itself is not here.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Noted {
    /// "FI…0785"
    pub mask: String,
    /// Made up by whoever has the number, anew with every start of it.
    pub id: u64,
    /// Whether it stood in what a web page shows.
    pub is_web: bool,
    /// Where it stood. `None`: nobody can tell, so writing it anywhere is asked.
    pub from: Option<Place>,
}

/// Where this stands, as the phone itself says it and not the page. `is_web`: it is of a web page.
pub fn place(screen: &Screen, is_web: bool) -> Option<Place> {
    let bundle = screen.bundle_id.as_str();
    if bundle == vault::SAFARI {
        let (key, name) = vault::shown_site(screen)?;
        return is_web.then_some(Place { key, name });
    }
    let is_app = !is_web && !guard::is_browser(bundle) && !["", HOME_SCREEN].contains(&bundle);
    is_app.then(|| Place { key: format!("app:{bundle}"), name: screen.app.clone() })
}

/// Whether another place is in front than this one. With its keyboard up Safari may show no address.
pub fn has_left(screen: &Screen, app: &str, place: Option<&Place>) -> bool {
    screen.bundle_id != app || vault::shown_site(screen).is_some_and(|(key, _)| screen.bundle_id == vault::SAFARI && place.is_none_or(|place| place.key != key))
}

const MAIL: &str = "com.apple.mobilemail";

/// Whether what is written here is on its way to somebody, as in a chat or a mail.
pub fn is_sent(screen: &Screen) -> bool {
    // lower case first, or "WhatsApp" reads as two words
    let app = screen.app.to_lowercase();
    let name = fold(&app);
    let is_mail = screen.bundle_id == MAIL || [" mail ", " gmail ", " outlook ", " posta "].iter().any(|word| name.contains(word));
    // only what can be pressed: a page may say "send the rent" and have nothing to send it with
    let sends = |item: &Item| !item.role.is_passive() && !item.role.takes_text() && guard::risk_of_item(item, screen) == Some(guard::Risk::Send);
    is_mail || guard::is_for_talking(&app) || screen.items.iter().any(sends)
}

/// Something in a text that was cut out of a page before anybody read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mask {
    /// "FI…0785"
    Account(String),
    /// Of a card, a code or a key.
    Other,
}

/// Every mask in a text, as `core::conceal` leaves them. In a link it may be written with "%".
pub fn masks(text: &str) -> Vec<Mask> {
    let text: Vec<char> = decoded(text).chars().collect();
    let is_digit = |at: usize| text.get(at).is_some_and(char::is_ascii_digit);
    let is_free = |at: Option<usize>| at.and_then(|at| text.get(at)).is_none_or(|c| !c.is_alphanumeric());
    let is_of_number = |c: &char| c.is_ascii_uppercase() || c.is_ascii_digit();
    let mut found: Vec<Mask> = text.windows(4).filter(|four| four.iter().all(|c| *c == '•')).take(1).map(|_| Mask::Other).collect();
    for (at, _) in text.iter().enumerate().filter(|(_, c)| **c == '…') {
        let end = text.get(at + 1..at + 5);
        let has_country = at >= 2 && text[at - 2..at].iter().all(char::is_ascii_uppercase) && is_free(at.checked_sub(3));
        let is_account = has_country && end.is_some_and(|end| end.iter().all(is_of_number) && end.iter().any(char::is_ascii_digit)) && !text.get(at + 5).is_some_and(is_of_number);
        if is_account {
            found.push(Mask::Account(text[at - 2..at + 5].iter().collect()));
        } else if is_free(at.checked_sub(1)) && (1..5).all(|after| is_digit(at + after)) && !is_digit(at + 5) {
            found.push(Mask::Other);
        }
    }
    found
}

fn decoded(text: &str) -> String {
    let mut bytes = text.as_bytes();
    let mut plain = Vec::with_capacity(bytes.len());
    while let Some((first, rest)) = bytes.split_first() {
        let hex = rest.get(..2).filter(|_| *first == b'%').and_then(|two| std::str::from_utf8(two).ok()).and_then(|two| u8::from_str_radix(two, 16).ok());
        plain.push(hex.unwrap_or(*first));
        bytes = if hex.is_some() { &rest[2..] } else { rest };
    }
    String::from_utf8_lossy(&plain).into_owned()
}

/// One number that was read, and everywhere it was.
#[derive(Debug, Clone)]
pub struct Read {
    pub mask: String,
    pub id: u64,
    places: Vec<Place>,
}

impl Read {
    pub fn was_at(&self, place: &Place) -> bool {
        self.places.iter().any(|known| known.key == place.key)
    }

    /// For the owner.
    pub fn read_at(&self) -> String {
        let names: Vec<&str> = self.places.iter().map(|place| place.name.as_str()).collect();
        if names.is_empty() { say!("ekranda", "on the screen") } else { names.join(", ") }
    }
}

/// The numbers that were read since a request began, for all of its parts. It is kept in memory only.
#[derive(Debug, Default)]
pub struct Numbers {
    /// By the number of the request. The last one begun is at the end.
    requests: Vec<(String, Vec<Read>)>,
}

impl Numbers {
    /// A request begins, or goes on. Whatever `is_open` no longer is forgotten.
    pub fn begin(&mut self, request: &str, is_open: impl Fn(&str) -> bool) {
        let at = self.requests.iter().position(|(id, _)| id == request);
        let now = at.map_or_else(|| (request.to_owned(), Vec::new()), |at| self.requests.remove(at));
        self.requests.retain(|(id, _)| is_open(id));
        self.requests.push(now);
    }

    pub fn note(&mut self, seen: &[Noted]) {
        let Some((_, known)) = self.requests.last_mut() else { return };
        for noted in seen {
            let at = known.iter().position(|read| read.id == noted.id).unwrap_or_else(|| {
                known.push(Read { mask: noted.mask.clone(), id: noted.id, places: Vec::new() });
                known.len() - 1
            });
            if let Some(place) = noted.from.as_ref().filter(|place| !known[at].was_at(place)) {
                known[at].places.push(place.clone());
            }
        }
    }

    /// Every number with this mask.
    pub fn with_mask(&self, mask: &str) -> Vec<&Read> {
        self.requests.last().into_iter().flat_map(|(_, known)| known).filter(|read| read.mask == mask).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ax::traits;
    use crate::core::screen::tests::page;

    #[test]
    fn a_mask_is_told_from_what_only_looks_like_one() {
        let account = |mask: &str| Mask::Account(mask.into());
        for text in ["ZZ…2617", "Kira ZZ…2617 numarasına", "ZZ…2617kopyala", "sms:1&body=ZZ%E2%80%A62617", "(ZZ…2617)"] {
            assert_eq!(masks(text), [account("ZZ…2617")], "{text}");
        }
        assert_eq!(masks("FI…0785 ve TR…1326"), [account("FI…0785"), account("TR…1326")]);
        for text in ["…4242", "Kart …4242, son 04/29", "Kod: ••••", "whatsapp://send?text=%E2%80%A64242"] {
            assert_eq!(masks(text), [Mask::Other], "{text}");
        }
        for text in ["Daha fazla…", "Yükleniyor…2026", "OK…YEAH", "• süt • ekmek", "24.12.2026", "…12345", "abc%2"] {
            assert_eq!(masks(text), [], "{text}");
        }
    }

    fn on(bundle: &str, app: &str, rows: &[(i64, u64, &str, &str)]) -> Screen {
        Screen { bundle_id: bundle.into(), app: app.into(), ..page(rows) }
    }

    #[test]
    fn the_place_is_what_the_phone_says_and_not_the_page() {
        let safari = |address: &str| on(vault::SAFARI, "Safari", &[(49, traits::TEXT_FIELD, "Address", address), (48, traits::WEB, "Address", "banka.example")]);
        let key = |screen: &Screen, is_web: bool| place(screen, is_web).map(|place| place.key);
        assert_eq!(key(&safari("\u{200e}mercan.example"), true).as_deref(), Some("https:mercan.example"));
        assert_eq!(key(&safari("Not Secure, \u{200e}mercan.example"), true).as_deref(), Some("http:mercan.example"));
        // what stands there without being of the page is nobody's in particular, and so is a page without an address
        assert_eq!((key(&safari("mercan.example"), false), key(&safari("mercan kahve"), true)), (None, None));
        let mercan = |is_web| key(&on("fi.mercan", "Mercan", &[]), is_web);
        // a page inside an app may be anybody's, and so is one in another browser
        assert_eq!((mercan(false).as_deref(), mercan(true)), (Some("app:fi.mercan"), None));
        assert_eq!((key(&on("com.google.chrome.ios", "Chrome", &[]), false), key(&on(HOME_SCREEN, "Home", &[]), false)), (None, None));
    }

    #[test]
    fn chats_and_mail_are_told_from_forms() {
        let form = on("fi.mercan", "Mercan", &[(48, traits::TEXT, "Send the rent", ""), (9, traits::BUTTON, "Next", "")]);
        assert!(!is_sent(&form));
        assert!(is_sent(&on("fi.mercan", "Mercan", &[(9, traits::BUTTON, "Gönder", "")])));
        for (bundle, app) in [("net.whatsapp.WhatsApp", "WhatsApp"), (MAIL, "Posta"), ("com.google.Gmail", "Gmail"), ("com.apple.MobileSMS", "Messages")] {
            assert!(is_sent(&on(bundle, app, &[])), "{app}");
        }
    }

    #[test]
    fn what_was_read_is_forgotten_when_the_request_is_over() {
        let noted = |id| Noted { mask: "ZZ…2617".into(), id, is_web: true, from: None };
        let mut numbers = Numbers::default();
        numbers.note(&[noted(1)]);
        assert!(numbers.with_mask("ZZ…2617").is_empty(), "before any request there is nobody to know it for");
        numbers.begin("a", |_| false);
        numbers.note(&[noted(1), noted(1)]);
        numbers.begin("a", |_| false);
        assert_eq!(numbers.with_mask("ZZ…2617").len(), 1, "a later part of the same job");
        // a job that waits for him keeps what it has read
        numbers.begin("b", |id| id == "a");
        assert!(numbers.with_mask("ZZ…2617").is_empty());
        numbers.begin("a", |_| false);
        assert_eq!(numbers.with_mask("ZZ…2617").len(), 1);
        numbers.begin("b", |_| false);
        numbers.begin("a", |_| false);
        assert!(numbers.with_mask("ZZ…2617").is_empty());
    }
}
