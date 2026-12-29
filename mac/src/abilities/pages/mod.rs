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

use super::{Ability, Deed, Saying, Trouble, Work};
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
        Saying { said: &["* aç", "*'i aç", "* göster", "*'i göster", "*'e git", "*'e gir", "*'e bak", "Ayarlarda * aç", "Ayarlardan * aç", "Ayarlar'da *'i aç", "Ayarlar'dan *'i aç", "Ayarlarda *'i göster"], lines: &["page \"*1\""] },
        Saying { said: &["Yeni not aç", "Yeni bir not aç", "Yeni not oluştur"], lines: &["open \"Notlar\"", "tap \"Yeni not\"", "done \"Yeni not açık.\""] },
        // "son" points at something, so a star does not stand for it
        Saying { said: &["Son fotoğrafı aç", "Son fotoğrafı göster", "Son çektiğim fotoğrafı aç", "Son çektiğim fotoğrafı göster", "En son fotoğrafı göster"], lines: &["page \"Son Fotoğraf\""] },
        Saying { said: &["Son aramaları aç", "Son aramaları göster", "Son aramalarımı göster", "Son aramalarıma bak", "Son arananları göster"], lines: &["page \"Son Aramalar\""] },
        // who it was stands there, and somebody has to read it to him
        Saying { said: &["Beni kim aradı", "Kim aradı", "Kim aramış", "Beni kim aramış", "Beni kimler aradı", "Kimler aradı", "Beni arayan kim", "En son kim aradı", "Beni en son kim aradı"], lines: &["page \"Son Aramalar\"", "look"] },
        Saying { said: &["Kaç adım attım", "Bugün kaç adım attım", "Kaç adım atmışım", "Bugün kaç adım atmışım", "Bugün kaç adım yürüdüm", "Bugünkü adım sayım kaç", "Adım sayım kaç"], lines: &["page \"Adım Sayısı\"", "look"] },
        Saying { said: &["Son silinen fotoğrafları aç", "Son silinen fotoğrafları göster"], lines: &["page \"Silinen Fotoğraflar\""] },
        Saying { said: &["Pil sağlığım kaç", "Pil sağlığım ne kadar", "Pil sağlığım nasıl", "Pil sağlığım yüzde kaç", "Batarya sağlığım kaç", "Pilimin sağlığı kaç", "Pilimin sağlığı nasıl"], lines: &["page \"Pil Sağlığı\"", "answer value of \"Maksimum Kapasite\""] },
        Saying { said: &["Pilim kaç kere şarj oldu", "Pilimin devir sayısı kaç", "Kaç şarj döngüm var"], lines: &["page \"Pil Sağlığı\"", "answer value of \"Devir Sayısı\""] },
    ],
    fillers: &["fotograflardaki", "fotograflarda", "fitnesstaki", "telefonun", "telefonumun", "telefondaki", "telefonda", "telefonumda", "iphone un"],
};

/// Say that a page is meant and nothing about which one, as `endings::words` writes them.
const PAGE_WORDS: [&str; 5] = ["ayarlari", "ayari", "sayfasi", "bolumu", "menusu"];
const ENGLISH_PAGE_WORDS: [&str; 4] = ["seddings", "bage", "secdion", "menu"];

/// The words of a name without "ayarları", and whether that was there.
pub(super) fn parts(name: &str) -> (Vec<String>, bool) {
    let mut words = endings::words(name);
    let page_words: &[&str] = match Language::now() {
        Language::Turkish => &PAGE_WORDS,
        Language::English => {
            // "Sounds and Haptics" is "Sounds & Haptics"
            words.retain(|word| word != "and");
            &ENGLISH_PAGE_WORDS
        }
    };
    let is_page = words.len() > 1 && words.last().is_some_and(|last| page_words.contains(&last.as_str()));
    words.truncate(words.len() - usize::from(is_page));
    (words, is_page)
}

/// Whether this is what somebody means. "Kamera" does not mean the page "Kamera ayarları", but "Pil Sağlığı ayarları" means "Pil
/// Sağlığı". What is his he may call so: "pil sağlığım".
pub(super) fn is_meant(name: &str, said: &str) -> bool {
    let ((name, needs_word), (said, has_word)) = (parts(name), parts(said));
    (has_word || !needs_word) && endings::is_form_of(&said, &name, false)
}

/// The page that is called so, and the app it belongs to.
fn find(said: &str) -> Option<(&'static App, &'static Page)> {
    ALL.into_iter().find_map(|app| app.pages.iter().find(|page| page.names().iter().any(|name| is_meant(name, said))).map(|page| (app, page)))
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
