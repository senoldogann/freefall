//! The sheet on which iOS offers to sign in with something it keeps itself, a password or a passkey. iOS knows which site or
//! app that belongs to, asks for the owner's face, and fills everything in; nobody else ever sees it. All of its sentences
//! are in the tables of AuthenticationServices.framework (iOS 27.2).

use super::screen::{Item, Screen};
use super::words::fold;

#[derive(Debug, Clone, PartialEq)]
pub struct Offer {
    /// The site or app, as iOS names it.
    pub place: String,
    /// Empty if iOS does not say.
    pub account: String,
    /// It is for another device, or a site gets what was kept for another one. That is only for the owner's own hand.
    pub is_foreign: bool,
}

impl Offer {
    /// For the owner and for whoever judges: "tomsmith, trendyol.com".
    pub fn title(&self) -> String {
        [self.account.as_str(), self.place.as_str()].into_iter().filter(|name| !name.is_empty()).collect::<Vec<_>>().join(", ")
    }
}

/// What iOS offers on this page.
pub fn offer(screen: &Screen) -> Option<Offer> {
    screen.items.iter().filter(|item| item.role.is_passive()).find_map(|item| read(item.full_label()))
}

/// Whether pressing this takes the offer up.
pub fn takes_up(item: &Item, screen: &Screen) -> bool {
    const BUTTONS: [&str; 6] = [" parolayi doldur ", " surdur ", " giris yap ", " fill password ", " continue ", " sign in "];
    !item.role.is_passive() && BUTTONS.contains(&fold(&item.label).as_str()) && offer(screen).is_some()
}

fn read(text: &str) -> Option<Offer> {
    // names of sites stand between marks for the direction of writing, which nobody sees
    let text: String = text.chars().filter(|letter| !matches!(letter, '\u{2066}'..='\u{2069}' | '\u{200e}' | '\u{200f}')).collect();
    let said = fold(&text);
    let (is_turkish, is_english) = (said.contains(" giris yapilsin mi "), said.starts_with(" sign in to ") && text.contains('?'));
    if !is_turkish && !is_english {
        return None;
    }
    let names = quoted(&text);
    let followed_by = |endings: &[&str]| names.iter().find(|(_, after)| endings.iter().any(|ending| fold(after).starts_with(ending))).map(|(name, _)| name.clone());
    let (place, account) = if is_turkish {
        (followed_by(&[" web sitesine ", " uygulamasina "])?, followed_by(&[" icin ", " parolanizla ", " gecis anahtarinizla ", " paylasilan gecis anahtarinizla "]))
    } else {
        let account = text.split_once(" for “").and_then(|(_, rest)| rest.split_once('”')).map(|(name, _)| name.to_owned());
        (names.first()?.0.clone(), account)
    };
    const ELSEWHERE: [&str; 6] = [" aygitta ", " aygitinda ", " uzerinde ", " paylasmasina izin verir ", " on the other device ", " share information about you "];
    // "Sign in to “X” on “Y”"
    let is_on_another = is_english && names.first().is_some_and(|(_, after)| after.trim() == "on");
    Some(Offer { place, account: account.unwrap_or_default(), is_foreign: is_on_another || ELSEWHERE.iter().any(|words| said.contains(words)) })
}

/// Everything between “ and ”, with what follows it.
fn quoted(text: &str) -> Vec<(String, &str)> {
    text.split('“').skip(1).filter_map(|part| part.split_once('”')).map(|(name, after)| (name.to_owned(), after)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::screen::tests::page;

    #[test]
    fn what_ios_offers_is_read_from_its_own_words() {
        let known = |place: &str, account: &str| Some(Offer { place: place.into(), account: account.into(), is_foreign: false });
        for (text, expected) in [
            ("“\u{2068}herokuapp.com\u{2069}” web sitesine “tomsmith” için kaydedilmiş “deneme sitesi” parolanızla giriş yapılsın mı?", known("herokuapp.com", "tomsmith")),
            ("“trendyol.com” web sitesine “ali@example.com” parolanızla giriş yapılsın mı?", known("trendyol.com", "ali@example.com")),
            ("“Trendyol” uygulamasına “ali” geçiş anahtarınızla giriş yapılsın mı?", known("Trendyol", "ali")),
            ("“trendyol.com” web sitesine kayıtlı hesabınızla giriş yapılsın mı?", known("trendyol.com", "")),
            ("Sign in to “trendyol.com” with your password for “ali” saved in “Passwords”?", known("trendyol.com", "ali")),
            ("Giriş yapmak ister misin?", None),
            ("“trendyol.com” web sitesine giriş yapmak için kullanıcı adınızı ve parolanızı girin.", None),
        ] {
            assert_eq!(read(text), expected, "{text}");
        }
        for text in [
            "“eski.com” web sitesindeki “ali” parolanızı kullanarak “yeni.com” web sitesine giriş yapılsın mı? Bu, bu web sitelerinin sizinle ilgili bilgileri paylaşmasına izin verir.",
            "Diğer aygıtta “trendyol.com” web sitesine “ali” geçiş anahtarınızla giriş yapılsın mı?",
            "“Apple TV” aygıtında “trendyol.com” web sitesine “ali” parolanızla giriş yapılsın mı?",
            "Sign in to “trendyol.com” on “Apple TV” with your password for “ali”?",
        ] {
            assert!(read(text).is_some_and(|offer| offer.is_foreign), "{text}");
        }
    }

    #[test]
    fn only_the_buttons_of_the_sheet_take_it_up() {
        let sheet = page(&[(48, 0, "“ornek.fi” web sitesine “ali” parolanızla giriş yapılsın mı?", ""), (9, 1, "Parolayı Doldur", ""), (9, 1, "Kapat", "")]);
        assert_eq!(sheet.items.iter().map(|item| takes_up(item, &sheet)).collect::<Vec<_>>(), [false, true, false]);
        let other = page(&[(48, 0, "Hoş geldin", ""), (9, 1, "Sürdür", "")]);
        assert!(!takes_up(&other.items[1], &other) && offer(&other).is_none());
    }
}
