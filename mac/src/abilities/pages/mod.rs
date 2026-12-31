//! Pages that open by their name, in one step and without anybody looking for them: one file for each app, with the links that
//! iOS 27.2 uses itself, read in its own code (research_notes/2026-12-25-settings.md).
//!
//! To add an app: a file with its `App`, and a line in `ALL`.

mod camera;
mod contacts;
mod find_my;
mod fitness;
mod health;
mod notes;
mod phone;
mod photos;
mod settings;
mod store;

#[cfg(test)]
pub(super) mod as_before;

use std::sync::LazyLock;

use super::{Ability, Deed, Lines, Saying, Trouble, Work, spoken};
use crate::core::action::all_quoted;
use crate::core::catalog::Catalog;
use crate::core::endings;
use crate::language::Language;
use crate::ports::Device;

const ALL: [&App; 10] = [&settings::SETTINGS, &photos::PHOTOS, &camera::CAMERA, &phone::PHONE, &contacts::CONTACTS, &notes::NOTES, &store::STORE, &fitness::FITNESS, &health::HEALTH, &find_my::FIND_MY];

pub struct App {
    bundle_id: &'static str,
    pages: &'static [Page],
}

/// "Kamera ayarları" is written with its second word, because "Kamera" alone is an app.
struct Page {
    /// First what iOS calls it, then what people do.
    turkish: &'static [&'static str],
    english: &'static [&'static str],
    link: &'static str,
}

const fn page(turkish: &'static [&'static str], english: &'static [&'static str], link: &'static str) -> Page {
    Page { turkish, english, link }
}

impl Page {
    fn names(&self) -> &'static [&'static str] {
        match Language::now() {
            Language::Turkish => self.turkish,
            Language::English => self.english,
        }
    }
}

pub const PAGE: Ability = Ability {
    verb: "page",
    manual: &[(
        "page \"Pil Sağlığı\"",
        "go straight to a page by its name alone, never with open, find or a link: any page of Ayarlar, the one about an app such as page \"WhatsApp\", and also \"Ekran Resimleri\", \"Son Fotoğraf\", \"Ön Kamera\", \"Son Aramalar\", \"Güncellemeler\", \"Adım Sayısı\"",
    )],
    read: |rest| match &all_quoted(rest)[..] {
        [name] => {
            let title = find(name).map_or(name.as_str(), |(_, page)| page.names()[0]);
            Some(Deed { work: Work::Page(name.clone()), doing: say!("{title} açılıyor", "Opening {title}"), done: say!("{title} açık.", "{title} is open."), risk: None })
        }
        _ => None,
    },
    sayings: &[
        Saying { said: spoken(&["* aç", "*'i aç", "* göster", "*'i göster", "*'e git", "*'e gir", "*'e bak", "Ayarlarda * aç", "Ayarlardan * aç", "Ayarlar'da *'i aç", "Ayarlar'dan *'i aç", "Ayarlarda *'i göster"], &["open *", "show *", "show me *", "go to *", "take me to *", "open * in settings", "show * in settings", "show me * in settings", "go to * in settings", "take me to * in settings"]), lines: Lines::Same(&["page \"*1\""]) },
        Saying { said: spoken(&["Yeni not aç", "Yeni bir not aç", "Yeni not oluştur"], &["new note", "open new note", "open a new note", "create new note", "create a new note", "start new note", "start a new note", "write new note", "write a new note"]), lines: Lines::Each(spoken(&["open \"Notlar\"", "tap \"Yeni not\"", "done \"Yeni not açık.\""], &["open \"Notes\"", "tap \"New Note\"", "done \"A new note is open.\""])) },
        // "son", "my" and "recent" point at something, so a star does not stand for them
        Saying { said: spoken(&[], &["open my card", "show my card"]), lines: Lines::Same(&["page \"My Card\""]) },
        Saying { said: spoken(&[], &["open my rings", "show my rings"]), lines: Lines::Same(&["page \"My Rings\""]) },
        Saying { said: spoken(&[], &["show my steps", "open my steps"]), lines: Lines::Same(&["page \"My Steps\""]) },
        Saying { said: spoken(&[], &["show my screenshots", "open my screenshots"]), lines: Lines::Same(&["page \"My Screenshots\""]) },
        Saying { said: spoken(&[], &["show my videos", "open my videos"]), lines: Lines::Same(&["page \"My Videos\""]) },
        Saying { said: spoken(&[], &["show my subscriptions", "open my subscriptions"]), lines: Lines::Same(&["page \"My Subscriptions\""]) },
        Saying { said: spoken(&["Son fotoğrafı aç", "Son fotoğrafı göster", "Son çektiğim fotoğrafı aç", "Son çektiğim fotoğrafı göster", "En son fotoğrafı göster"], &["open last photo", "show last photo", "open latest photo", "show latest photo", "open my last photo", "show my last photo", "open my latest photo", "show my latest photo", "show me my last photo", "show last photo I took"]), lines: Lines::Each(spoken(&["page \"Son Fotoğraf\""], &["page \"Last Photo\""])) },
        Saying { said: spoken(&["Son aramaları aç", "Son aramaları göster", "Son aramalarımı göster", "Son aramalarıma bak", "Son arananları göster"], &["open recent calls", "show recent calls", "show my recent calls", "check my recent calls"]), lines: Lines::Each(spoken(&["page \"Son Aramalar\""], &["page \"Recent Calls\""])) },
        // who it was stands there, and somebody has to read it to him
        Saying { said: spoken(&["Beni kim aradı", "Kim aradı", "Kim aramış", "Beni kim aramış", "Beni kimler aradı", "Kimler aradı", "Beni arayan kim", "En son kim aradı", "Beni en son kim aradı"], &["who called", "who called me", "who has called me", "who called me last"]), lines: Lines::Each(spoken(&["page \"Son Aramalar\"", "look"], &["page \"Recent Calls\"", "look"])) },
        Saying { said: spoken(&["Kaç adım attım", "Bugün kaç adım attım", "Kaç adım atmışım", "Bugün kaç adım atmışım", "Bugün kaç adım yürüdüm", "Bugünkü adım sayım kaç", "Adım sayım kaç"], &["how many steps today", "how many steps have I taken", "how many steps have I taken today", "how many steps did I take today", "what's my step count"]), lines: Lines::Each(spoken(&["page \"Adım Sayısı\"", "look"], &["page \"Step Count\"", "look"])) },
        Saying { said: spoken(&["Son silinen fotoğrafları aç", "Son silinen fotoğrafları göster"], &["open recently deleted photos", "show recently deleted photos"]), lines: Lines::Each(spoken(&["page \"Silinen Fotoğraflar\""], &["page \"Recently Deleted\""])) },
        Saying { said: spoken(&["Pil sağlığım kaç", "Pil sağlığım ne kadar", "Pil sağlığım nasıl", "Pil sağlığım yüzde kaç", "Batarya sağlığım kaç", "Pilimin sağlığı kaç", "Pilimin sağlığı nasıl"], &["what's my battery health", "what is my battery health", "how is my battery health", "how healthy is my battery"]), lines: Lines::Each(spoken(&["page \"Pil Sağlığı\"", "answer value of \"Maksimum Kapasite\""], &["page \"Battery Health\"", "answer value of \"Maximum Capacity\""])) },
        Saying { said: spoken(&["Pilim kaç kere şarj oldu", "Pilimin devir sayısı kaç", "Kaç şarj döngüm var"], &["how many charge cycles does my battery have", "how many times has my battery been charged", "what's my battery cycle count"]), lines: Lines::Each(spoken(&["page \"Pil Sağlığı\"", "answer value of \"Devir Sayısı\""], &["page \"Battery Health\"", "answer value of \"Cycle Count\""])) },
    ],
    fillers: spoken(&["fotograflardaki", "fotograflarda", "fitnesstaki", "telefonun", "telefonumun", "telefondaki", "telefonda", "telefonumda", "iphone un"], &["the"]),
};

/// Say that a page is meant and nothing about which one, as `endings::words` writes them.
const PAGE_WORDS: [&str; 5] = ["ayarlari", "ayari", "sayfasi", "bolumu", "menusu"];
const ENGLISH_PAGE_WORDS: [&str; 4] = ["seddings", "bage", "secdion", "menu"];

/// A name as it is compared: its words without "ayarları", and whether that was there.
pub(super) struct Name {
    words: Vec<String>,
    pub(super) is_page: bool,
}

impl Name {
    pub(super) fn read(name: &str, language: Language) -> Self {
        let mut words = endings::words(name);
        let page_words: &[&str] = match language {
            Language::Turkish => &PAGE_WORDS,
            Language::English => {
                // "Sounds and Haptics" is "Sounds & Haptics"
                words.retain(|word| word != "and");
                &ENGLISH_PAGE_WORDS
            }
        };
        let is_page = words.len() > 1 && words.last().is_some_and(|last| page_words.contains(&last.as_str()));
        words.truncate(words.len() - usize::from(is_page));
        Self { words, is_page }
    }

    /// Whether this is what somebody means. "Kamera" does not mean the page "Kamera ayarları", but "Pil Sağlığı ayarları" means "Pil
    /// Sağlığı". What is his he may call so: "pil sağlığım".
    fn is_meant_by(&self, said: &Self, language: Language) -> bool {
        // only Turkish hangs something on a name
        let is_it = match language {
            Language::Turkish => endings::is_form_of(&said.words, &self.words, false),
            Language::English => said.words == self.words,
        };
        (said.is_page || !self.is_page) && is_it
    }
}

/// The names of a table in both languages, read once: every part of a sentence asks for one, and reading them all each time took
/// longer than the rest of the lookup.
pub(super) struct Names<T> {
    turkish: Vec<(Name, T)>,
    english: Vec<(Name, T)>,
}

impl<T: Copy> Names<T> {
    /// Every one with its Turkish and its English names, in the order in which the first one counts.
    pub(super) fn of(table: impl Iterator<Item = (T, &'static [&'static str], &'static [&'static str])>) -> Self {
        let (mut turkish, mut english) = (Vec::new(), Vec::new());
        for (one, turkish_names, english_names) in table {
            turkish.extend(turkish_names.iter().map(|name| (Name::read(name, Language::Turkish), one)));
            english.extend(english_names.iter().map(|name| (Name::read(name, Language::English), one)));
        }
        Self { turkish, english }
    }

    /// The first that one of its names says.
    pub(super) fn find(&self, said: &Name, language: Language) -> Option<T> {
        let names = match language {
            Language::Turkish => &self.turkish,
            Language::English => &self.english,
        };
        names.iter().find(|(name, _)| name.is_meant_by(said, language)).map(|(_, one)| *one)
    }
}

static NAMES: LazyLock<Names<(&'static App, &'static Page)>> = LazyLock::new(|| Names::of(ALL.into_iter().flat_map(|app| app.pages.iter().map(move |page| ((app, page), page.turkish, page.english)))));

/// The page that is called so, and the app it belongs to.
fn find(said: &str) -> Option<(&'static App, &'static Page)> {
    let language = Language::now();
    NAMES.find(&Name::read(said, language), language)
}

/// Whether such a page is there. An app of Apple's can be removed.
pub fn is_there(name: &str, catalog: &Catalog) -> bool {
    find(name).is_some_and(|(app, _)| app.bundle_id == settings::SETTINGS.bundle_id || catalog.name(app.bundle_id).is_some())
}

/// Opens a page, or the one about an app.
pub async fn show<D: Device>(name: &str, phone: &mut D, catalog: &Catalog) -> Result<(), Trouble> {
    let (bundle_id, link) = match (find(name), catalog.find(name)) {
        (Some((app, page)), _) => (app.bundle_id, page.link.to_owned()),
        (None, Some(app)) => (settings::SETTINGS.bundle_id, format!("settings-navigation://com.apple.Settings.Apps/{}", app.bundle_id)),
        (None, None) => return Err(Trouble::Refused(format!("no page is known by the name {name}; open its app and look for it"))),
    };
    phone.open(bundle_id, Some(&link)).await?;
    Ok(())
}

#[cfg(test)]
pub(super) fn every_name() -> impl Iterator<Item = &'static str> {
    ALL.into_iter().flat_map(|app| app.pages).flat_map(|page| page.turkish.iter().chain(page.english)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_found_by_all_that_people_call_it() {
        let first = |said: &str| find(said).map(|(_, page)| page.names()[0]);
        for (said, expected) in [
            ("pil sağlığı", Some("Pil Sağlığı")),
            ("Pil Sağlığım", Some("Pil Sağlığı")),
            ("Pil Sağlığı ayarları", Some("Pil Sağlığı")),
            ("erişilebilirliğ", Some("Erişilebilirlik")),
            ("otomatik kilid", Some("Otomatik Kilit")),
            ("kamera ayarı", Some("Kamera ayarları")),
            ("wifi", Some("Wi-Fi")),
            ("duvar kağıdı", Some("Duvar Kâğıdı")),
            ("ekran görüntülerim", Some("Ekran Resimleri")),
            ("adım sayım", Some("Adım Sayısı")),
            ("app store güncellemeleri", Some("Güncellemeler")),
            // apps, and what is only like a page
            ("Kamera", None),
            ("Safari", None),
            ("Pil Sağlık", None),
            ("ayarları", None),
            ("", None),
        ] {
            assert_eq!(first(said), expected, "{said}");
        }
    }

    #[test]
    fn a_page_is_found_by_its_english_names() {
        let first = |said: &str| Language::English.within(|| find(said).map(|(_, page)| page.names()[0]));
        for (said, expected) in [
            ("Battery Health", Some("Battery Health")), ("battery health settings", Some("Battery Health")), ("Sounds and Haptics", Some("Sounds & Haptics")), ("auto-lock", Some("Auto-Lock")),
            ("Camera settings", Some("Camera settings")), ("Camera", None), ("Safari", None), ("settings", None), ("Pil Sağlığı", None),
        ] {
            assert_eq!(first(said), expected, "{said}");
        }
    }

    #[test]
    fn a_page_is_found_as_it_was_when_every_name_was_read_each_time() {
        let which = |found: Option<(&App, &Page)>| found.map(|(app, page)| (app.bundle_id, page.link, page.turkish, page.english));
        let before = |said: &str| ALL.into_iter().find_map(|app| app.pages.iter().find(|page| page.names().iter().any(|name| as_before::is_meant(name, said))).map(|page| (app, page)));
        for language in [Language::Turkish, Language::English] {
            language.within(|| {
                for said in as_before::sentences() {
                    assert_eq!(which(find(&said)), which(before(&said)), "{language:?} {said:?}");
                }
            });
        }
    }

    #[test]
    fn a_page_is_found_the_same_the_thousandth_time_and_after_200_words() {
        let long = "komşunun köpeği ".repeat(100);
        for _ in 0..1000 {
            assert_eq!(find("Pil Sağlığım").map(|(_, page)| page.link), Some("settings-navigation://com.apple.Settings.Battery/BATTERY_HEALTH_TITLE"));
            assert!(find("komşunun köpeğini").is_none());
        }
        for said in [long.clone(), format!("{long}ayarları"), format!("{long}Pil Sağlığı"), format!("Pil Sağlığı {long}")] {
            assert!(find(&said).is_none(), "{said}");
        }
    }

    /// Whoever adds one is told here what does not fit.
    #[test]
    fn no_name_stands_for_two_pages() {
        for (app, one) in ALL.into_iter().flat_map(|app| app.pages.iter().map(move |page| (app, page))) {
            for language in [Language::Turkish, Language::English] {
                let is_it_alone = || !one.names().is_empty() && one.names().iter().all(|name| find(name).is_some_and(|(_, found)| found.link == one.link));
                assert!(language.within(is_it_alone), "{:?} of {} is somebody else, too", language.within(|| one.names()), app.bundle_id);
            }
            assert!(one.link.contains(':'), "{}", one.link);
        }
        let leads_there = |link: &str| link.starts_with("prefs:root=") || link.starts_with("settings-navigation://com.apple.Settings.");
        assert!(settings::SETTINGS.pages.iter().all(|page| leads_there(page.link)));
    }
}
