//! Which names may get into a map: those that interfaces are made of, and nothing the owner has said, written or been shown.

use std::collections::HashSet;
use std::sync::LazyLock;

use super::super::screen::Screen;
use super::super::words::fold;
use super::super::{endings, guard};

/// Words that interfaces are made of, folded, in Turkish, English and Finnish. Names of people are left out, even where they are
/// words, such as Deniz.
static THINGS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| include_str!("words.txt").split_whitespace().collect());
/// Those that say what a button does.
static DEEDS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| include_str!("deeds.txt").split_whitespace().collect());

/// Deeds that can be taken back or only show something, whatever stands next to them.
const HARMLESS: [&str; 81] = [
    "olustur", "ekle", "duzenle", "kaydet", "geri", "ileri", "sonraki", "onceki", "atla", "ac", "ara", "goster", "gizle", "sec", "filtrele", "sirala", "kesfet", "kesfedin", "oynat", "duraklat", "indir",
    "arsivle", "isaretle", "sabitle", "kopyala", "yapistir", "tara", "yaz", "yazin", "bul", "explore", "discover", "search", "find", "create", "compose", "add", "edit", "save", "back", "next", "previous",
    "skip", "open", "write", "play", "pause", "mute", "download", "read", "pin", "copy", "paste", "scan", "show", "hide", "select", "filter", "sort", "view", "tutki", "loydä", "hae", "luo", "lisää", "muokkaa",
    "tallenna", "takaisin", "seuraava", "edellinen", "ohita", "avaa", "kirjoita", "toista", "näytä", "piilota", "valitse", "suodata", "järjestä", "archive", "record",
];
/// Deeds that are harmless as long as nobody says to what: "İptal" closes a page, "Rezervasyonu iptal et" does more.
const HARMLESS_ALONE: [&str; 19] = [
    "yenile", "vazgec", "iptal", "kapat", "durdur", "baslat", "cal", "degistir", "cancel", "close", "stop", "start", "refresh", "change", "clear", "peruuta", "sulje", "päivitä", "temizle",
];

const LONGEST_NAME: usize = 32;
const MOST_WORDS: usize = 4;

/// Names are written with capitals inside, but are one word.
pub(super) fn folded(name: &str) -> String {
    fold(&name.to_lowercase())
}

/// A name that is short and says nothing but words, without the dots and marks around it.
pub(super) fn plain_name(label: &str) -> Option<String> {
    let name = label.trim().trim_matches(|c: char| !c.is_alphanumeric());
    let is_plain = name.chars().all(|c| c.is_alphabetic() || matches!(c, ' ' | '-' | '&' | '\u{307}'));
    let is_short = name.chars().count() <= LONGEST_NAME && name.split_whitespace().count() <= MOST_WORDS;
    (!name.is_empty() && is_plain && is_short).then(|| name.to_owned())
}

fn is_known_word(word: &str) -> bool {
    THINGS.contains(word) || DEEDS.contains(word)
}

/// Whether all of a name are words of interfaces.
pub(super) fn is_of_interfaces(name: &str) -> bool {
    folded(name).split_whitespace().all(is_known_word)
}

/// The same for whatever is written on something.
pub(super) fn own_name(label: &str) -> Option<String> {
    plain_name(label).filter(|name| is_of_interfaces(name))
}

/// Whether the guard knows what a button of this name does. Of any other one nobody may be told that it is the usual end of a way: it
/// would be pressed without a question.
pub(super) fn is_judged(name: &str) -> bool {
    let folded = folded(name);
    let words: Vec<&str> = folded.split_whitespace().collect();
    let is_harmless = |word: &&str| !DEEDS.contains(*word) || HARMLESS.contains(word);
    guard::risk_of_control(name, &Screen::default()).is_some() || guard::is_confirmation(name) || words.iter().all(is_harmless) || (words.len() == 1 && HARMLESS_ALONE.contains(&words[0]))
}

/// Something that is his.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Text {
    folded: String,
    words: Vec<String>,
}

/// What the owner has said, what is known of him, what was written for him and which rows were pressed. It is not the app's.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Said(Vec<Text>);

impl Said {
    pub fn new(texts: &[&str]) -> Self {
        texts.iter().fold(Self::default(), |said, text| said.and(text))
    }

    /// Line by line, because the first line of a note becomes its name.
    pub fn and(mut self, text: &str) -> Self {
        let lines = text.lines().filter(|line| !line.trim().is_empty()).map(|line| Text { folded: fold(line), words: endings::words(line) });
        // behind what is there: gathered anew each time, hundreds of facts would be moved hundreds of times
        self.0.extend(lines);
        self
    }

    /// What stands on a row, "Destek Grubu, Ali: Geliyorum, 12:30". Its first part is the heading of the page that opens.
    pub fn and_row(self, label: &str) -> Self {
        label.split([',', '\n']).fold(self.and(label), Self::and)
    }

    /// Whether nothing is his, so that no name can be.
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Of a single word that every app writes on its buttons nobody can say that it is his, unless it was all he said. Of several
    /// that he said in a row he may have made a name, as in "Destek grubuna yaz", but not of an order such as "favorilere ekle".
    pub(super) fn has(&self, name: &str) -> bool {
        let (whole, words, folded) = (fold(name), endings::words(name), folded(name));
        let is_his = |word: &str| !is_known_word(word) && endings::words(word).iter().any(|word| self.0.iter().flat_map(|text| &text.words).any(|said| endings::is_same_word(said, word)));
        let is_order = || folded.split_whitespace().any(|word| DEEDS.contains(word));
        let is_said = |text: &Text| words.len() > 1 && text.words.windows(words.len()).any(|part| endings::is_form_of(part, &words, false));
        self.0.iter().any(|text| text.folded == whole) || folded.split_whitespace().any(is_his) || (!is_order() && self.0.iter().any(is_said))
    }
}

/// With which somebody asks for a thing to be found or shown.
const SEEKING: [&str; 9] = ["ac", "ara", "arat", "bul", "goster", "cal", "dinle", "izle", "oynat"];

/// Whether a request only wants something found that no interface calls so, as "Duolingo sayfasını aç" does. The search of the app
/// leads there at once, and no map says more.
pub fn is_seeking(request: &str, app_name: &str) -> bool {
    let app = endings::words(app_name);
    let words = endings::words(request);
    let is_order = |word: &str| SEEKING.iter().flat_map(|order| endings::words(order)).any(|order| endings::is_order(word, &order));
    let ends_so = words.iter().rev().take(2).any(|word| is_order(word));
    let is_common = |word: &String| THINGS.iter().any(|thing| endings::words(thing).iter().any(|thing| endings::is_same_word(thing, word))) || DEEDS.contains(word.as_str());
    let is_of_app = |word: &String| app.iter().any(|name| endings::is_same_word(name, word));
    ends_so && words.iter().any(|word| word.len() > 2 && !is_order(word) && !is_of_app(word) && !is_common(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_deed_is_judged_or_harmless() {
        // what these do is said by the word behind them, and without it they are not learned
        let halves = ["takip", "takipte", "kabul", "izin", "following", "allow", "sign", "log", "delete", "kirjaudu"];
        for deed in DEEDS.iter() {
            assert!(is_judged(deed) || halves.contains(deed), "{deed}");
        }
        for whole in ["Takip et", "Kabul et", "İzin ver", "Sign in", "Log out"] {
            assert!(is_judged(whole) && is_of_interfaces(whole), "{whole}");
        }
        assert!(HARMLESS.iter().chain(&HARMLESS_ALONE).all(|word| DEEDS.contains(word)));
    }

    #[test]
    fn what_ends_in_front_of_everybody_is_a_risk_or_unknown() {
        for (name, risk) in [("Julkaise", guard::Risk::Publish), ("Jaa", guard::Risk::Publish), ("Poista", guard::Risk::Delete), ("Lähetä", guard::Risk::Send), ("Seuraa", guard::Risk::React), ("Tykkää", guard::Risk::React), ("Confirm booking", guard::Risk::Pay), ("Add to your story", guard::Risk::Publish)] {
            assert_eq!((guard::risk_of_control(name, &Screen::default()), is_judged(name)), (Some(risk), true), "{name}");
        }
        for name in ["Rezervasyon iptal", "Cancel trip", "Apply filters", "Takipte", "Start live video", "Accept all orders and"] {
            assert!(!is_judged(name) || guard::risk_of_control(name, &Screen::default()).is_some(), "{name}");
        }
        for name in ["İptal", "Yeni sohbet", "Favorilere ekle", "Kaydet", "Ayarlar", "Close"] {
            assert!(is_judged(name), "{name}");
        }
    }

    #[test]
    fn a_name_he_made_of_common_words_is_his() {
        let said = Said::new(&["Destek grubuna geç kalacağım yaz", "Hesap kaydı\nsüt aldım"]).and_row("Seyahat, Ali: Paylaş dedi, 12:30");
        for his in ["Destek Grubu", "Hesap kaydı", "Seyahat"] {
            assert!(own_name(his).is_some() && said.has(his), "{his}");
        }
        assert!(!said.has("Yaz") && !said.has("Paylaş") && !said.has("Destek"));
        // an order is no name, however often he says it
        assert!(!Said::new(&["Bunu favorilere ekle"]).has("Favorilere ekle") && Said::new(&["Favorilere ekle"]).has("Favorilere ekle"));
    }

    #[test]
    fn whoever_only_seeks_something_needs_no_map() {
        for (request, app) in [("App Store'da Duolingo sayfasını aç", "App Store"), ("Spotify'da Tarkan çal", "Spotify"), ("Spotify'da Tarkan çalsana", "Spotify"), ("YouTube'da kedi videosu bul", "YouTube"), ("Haritalar'da Kauppatori'yi gösterir misin", "Haritalar")] {
            assert!(is_seeking(request, app), "{request}");
        }
        for (request, app) in [("Spotify'da çalma listelerimi aç", "Spotify"), ("X'te kar yağdı diye gönderi paylaş", "X"), ("Reddit'te bildirimlerimi göster", "Reddit"), ("Spotify'da Tarkan'ı takip et", "Spotify")] {
            assert!(!is_seeking(request, app), "{request}");
        }
    }
}
