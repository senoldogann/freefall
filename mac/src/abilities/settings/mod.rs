//! The app Ayarlar: every page of it opens by its name, and the switches people ask for are turned while they wait for nothing.

mod pages;

use std::time::Duration;

use tokio::time::Instant;

use super::{Ability, Deed, Saying, Trouble, Work};
use crate::ax::{self, Act, AxError, ObjectRef};
use crate::core::action::all_quoted;
use crate::core::catalog::Catalog;
use crate::core::endings;
use crate::core::guard::{Risk, SETTINGS};
use crate::core::screen::{self, Item, Role, has_reached};
use crate::ports::Device;
use pages::{PAGES, Page, SWITCHES, Switch};

pub const PAGE: Ability = Ability {
    verb: "settings",
    manual: &[("settings \"Pil Sağlığı\"", "open a page of Ayarlar by its name, or the one about an app: settings \"WhatsApp\"; surer than a link")],
    read: |rest| match &all_quoted(rest)[..] {
        [name] => {
            let title = page(name).map_or(name.as_str(), |page| page.names[0]);
            Some(Deed { work: Work::Page(name.clone()), doing: format!("{title} açılıyor"), done: format!("{title} açık."), risk: None })
        }
        _ => None,
    },
    sayings: &[
        Saying { said: &["* aç", "*'i aç", "* göster", "*'i göster", "*'e git", "*'e gir", "*'e bak", "Ayarlar'da *'i aç", "Ayarlar'dan *'i aç", "Ayarlarda * aç", "Ayarlardan * aç", "Ayarlarda *'i göster"], lines: &["settings \"*1\""] },
        Saying { said: &["Pil sağlığım kaç", "Pil sağlığım ne kadar", "Pil sağlığım nasıl", "Pil sağlığım yüzde kaç", "Batarya sağlığım kaç", "Pilimin sağlığı kaç", "Pilimin sağlığı nasıl"], lines: &["settings \"Pil Sağlığı\"", "answer value of \"Maksimum Kapasite\""] },
        Saying { said: &["Pilim kaç kere şarj oldu", "Pilimin devir sayısı kaç", "Kaç şarj döngüm var"], lines: &["settings \"Pil Sağlığı\"", "answer value of \"Devir Sayısı\""] },
    ],
    fillers: &["telefonun", "telefonumun", "telefondaki", "telefonda", "telefonumda", "iphone'un"],
};

pub const SWITCH: Ability = Ability {
    verb: "switch",
    manual: &[(
        "switch \"Düşük Güç Modu\" on",
        "turn a setting, also off, and come back; it knows Wi-Fi, Bluetooth, Uçak Modu, Hücresel Veri, Kişisel Erişim Noktası, Düşük Güç Modu, Konum Servisleri, Sessiz Mod, True Tone, Night Shift, Otomatik Parlaklık, Hep Açık Ekran, Kalın Metin",
    )],
    read: |rest| {
        let (name, is_on) = name_and_state(rest)?;
        let known = switch(&name);
        let title = known.map_or(name.as_str(), |switch| switch.names[0]);
        let risk = known.map(|switch| if switch.cuts == Some(is_on) { Risk::Connection } else { Risk::Setting });
        let (order, doing, state) = if is_on { ("aç", "açılıyor", "açık") } else { ("kapat", "kapatılıyor", "kapalı") };
        Some(Deed { doing: format!("{title} {doing}"), done: format!("{title} {state}."), risk: risk.map(|risk| (risk, format!("{title}: {order}"))), work: Work::Switch(name, is_on) })
    },
    sayings: &[
        Saying { said: &["* aç", "*'i aç", "* etkinleştir", "*'i etkinleştir", "*'i çalıştır", "*'e geç", "*'e al", "Telefonu *'e al"], lines: &["switch \"*1\" on"] },
        Saying { said: &["* kapat", "*'i kapat", "* devre dışı bırak", "*'i devre dışı bırak", "*'i etkisizleştir", "*'den çık", "Telefonu *'den çıkar"], lines: &["switch \"*1\" off"] },
        Saying { said: &["Telefonu sessize al", "Sessize al"], lines: &["switch \"Sessiz Mod\" on"] },
        Saying { said: &["Telefonu sessizden çıkar", "Sessizden çıkar", "Sessizden çık"], lines: &["switch \"Sessiz Mod\" off"] },
    ],
    fillers: PAGE.fillers,
};

pub const NOTIFICATIONS: Ability = Ability {
    verb: "notifications",
    manual: &[("notifications \"WhatsApp\" off", "let an app send no notifications any more; also on")],
    read: |rest| {
        let (app, is_on) = name_and_state(rest)?;
        let (doing, state) = if is_on { ("açılıyor", "açık") } else { ("kapatılıyor", "kapalı") };
        Some(Deed { doing: format!("{app} bildirimleri {doing}"), done: format!("{app} bildirimleri {state}."), risk: Some((Risk::Setting, format!("{app} bildirimleri: {state}"))), work: Work::Notifications(app, is_on) })
    },
    sayings: &[
        Saying { said: &["* bildirimlerini kapat", "*'in bildirimlerini kapat", "*'den gelen bildirimleri kapat", "* uygulamasının bildirimlerini kapat"], lines: &["notifications \"*1\" off"] },
        Saying { said: &["* bildirimlerini aç", "*'in bildirimlerini aç", "* uygulamasının bildirimlerini aç"], lines: &["notifications \"*1\" on"] },
    ],
    fillers: PAGE.fillers,
};

fn name_and_state(rest: &str) -> Option<(String, bool)> {
    let is_on = match rest.rsplit('"').next()?.trim() {
        "on" => true,
        "off" => false,
        _ => return None,
    };
    match &all_quoted(rest)[..] {
        [name] => Some((name.clone(), is_on)),
        _ => None,
    }
}

/// Say that a page is meant and nothing about which one.
const PAGE_WORDS: [&str; 5] = ["ayarlari", "ayari", "sayfasi", "bolumu", "menusu"];

/// The words of a name without "ayarları", and whether that was there.
fn parts(name: &str) -> (Vec<String>, bool) {
    let mut words = endings::words(name);
    let is_page = words.len() > 1 && words.last().is_some_and(|last| PAGE_WORDS.contains(&last.as_str()));
    words.truncate(words.len() - usize::from(is_page));
    (words, is_page)
}

/// Whether this is what somebody means. "Kamera" does not mean the page "Kamera ayarları", but "Pil Sağlığı ayarları" means "Pil
/// Sağlığı". What is his he may call so: "pil sağlığım".
fn is_meant(name: &str, said: &str) -> bool {
    let ((name, needs_word), (said, has_word)) = (parts(name), parts(said));
    let is_mine = |said: &[String]| matches!((said.split_last(), name.split_last()), (Some((his, start)), Some((last, before))) if start == before && his.strip_suffix('m') == Some(last));
    (has_word || !needs_word) && (said == name || is_mine(&said))
}

pub fn page(said: &str) -> Option<&'static Page> {
    PAGES.iter().find(|page| page.names.iter().any(|name| is_meant(name, said)))
}

/// Whoever says "Bluetooth ayarları" means the page and not the switch.
pub fn switch(said: &str) -> Option<&'static Switch> {
    let (_, is_page) = parts(said);
    SWITCHES.iter().find(|switch| !is_page && switch.names.iter().any(|name| is_meant(name, said)))
}

/// So long a page may take to show its switches.
const TIME_TO_APPEAR: Duration = Duration::from_secs(3);
/// A switch that was pressed shows it within this time, or something asks first.
const TIME_TO_TURN: Duration = Duration::from_millis(1500);
const BETWEEN_LOOKS: Duration = Duration::from_millis(60);

/// Opens a page, or the one about an app.
pub async fn show<D: Device>(name: &str, phone: &mut D, catalog: &Catalog) -> Result<(), Trouble> {
    let link = match (page(name), catalog.find(name)) {
        (Some(page), _) => page.link.to_owned(),
        (None, Some(app)) => format!("settings-navigation://com.apple.Settings.Apps/{}", app.bundle_id),
        (None, None) => return Err(Trouble::Refused(format!("no page is known by the name {name}; open \"Ayarlar\" and look for it"))),
    };
    phone.open(SETTINGS, Some(&link)).await?;
    Ok(())
}

pub async fn turn<D: Device>(name: &str, is_on: bool, phone: &mut D) -> Result<(), Trouble> {
    let Some(switch) = switch(name) else {
        return Err(Trouble::Refused(format!("no switch is known by the name {name}; go to its page and use set")));
    };
    bring_to(switch.link, switch.label, is_on, phone).await
}

pub async fn let_notify<D: Device>(app: &str, is_on: bool, phone: &mut D, catalog: &Catalog) -> Result<(), Trouble> {
    let Some(app) = catalog.find(app) else { return Err(Trouble::Refused(format!("there is no app called {app}"))) };
    bring_to(&format!("prefs:root=NOTIFICATIONS_ID&path={}", app.bundle_id), "Bildirimlere İzin Ver", is_on, phone).await
}

/// Turns a switch on the page behind a link, looks whether it did, and goes back to where the owner was. Where iOS asks first, the
/// page stays open for whoever thinks.
async fn bring_to<D: Device>(link: &str, label: &str, is_on: bool, phone: &mut D) -> Result<(), Trouble> {
    let root = ax::front_app(phone.eyes()).await?;
    let before = ax::bundle_id(phone.eyes(), root).await?;
    let process = phone.open(SETTINGS, Some(link)).await?;
    let wanted = if is_on { "1" } else { "0" };
    let item = find(label, process, phone).await?;
    if !has_reached(&item.value, wanted) {
        ax::act(phone.eyes(), item.object, Act::Press).await?;
        let start = Instant::now();
        while !shows(wanted, item.object, phone).await? {
            if start.elapsed() > TIME_TO_TURN {
                return Err(Trouble::Refused(format!("{label} was pressed and still shows what it did before; iOS may be asking something")));
            }
            tokio::time::sleep(BETWEEN_LOOKS).await;
        }
    }
    phone.open(&before, None).await?;
    Ok(())
}

/// Whether a switch shows this now. One that lies behind a question shows nothing.
async fn shows<D: Device>(wanted: &str, switch: ObjectRef, phone: &D) -> Result<bool, AxError> {
    match ax::look_at(phone.eyes(), switch).await {
        Err(AxError::Refused { .. }) => Ok(false),
        element => Ok(has_reached(&element?.value, wanted)),
    }
}

/// The switch with this name, as soon as its page shows it.
async fn find<D: Device>(label: &str, process: i64, phone: &D) -> Result<Item, Trouble> {
    let start = Instant::now();
    loop {
        let root = ax::front_app(phone.eyes()).await?;
        let elements = match ax::walk(phone.eyes(), root).await {
            // what is just coming has nothing to show
            Err(AxError::Refused { .. }) => Vec::new(),
            elements => elements?,
        };
        let is_it = |item: &Item| item.role == Role::Switch && screen::is_named(item, label);
        if let Some(item) = screen::encode("", &elements).items.into_iter().find(is_it).filter(|_| root.pid == process) {
            return Ok(item);
        }
        if start.elapsed() > TIME_TO_APPEAR {
            return Err(Trouble::Refused(format!("the page shows no switch called {label}; look for it")));
        }
        tokio::time::sleep(BETWEEN_LOOKS).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_found_by_all_that_people_call_it() {
        let first = |said: &str| page(said).map(|page| page.names[0]);
        for (said, expected) in [
            ("pil sağlığı", Some("Pil Sağlığı")),
            ("Pil Sağlığım", Some("Pil Sağlığı")),
            ("Pil Sağlığı ayarları", Some("Pil Sağlığı")),
            ("erişilebilirliğ", Some("Erişilebilirlik")),
            ("otomatik kilid", Some("Otomatik Kilit")),
            ("kamera ayarı", Some("Kamera ayarları")),
            ("wifi", Some("Wi-Fi")),
            ("duvar kağıdı", Some("Duvar Kâğıdı")),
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

    /// Whoever adds one is told here what does not fit.
    #[test]
    fn no_name_stands_for_two_things_and_every_link_leads_into_the_settings() {
        for (at, one) in PAGES.iter().enumerate() {
            assert!(one.names.iter().all(|name| page(name).is_some_and(|found| found.link == one.link)), "{:?} is somebody else, too", PAGES[at].names);
        }
        assert!(SWITCHES.iter().all(|one| one.names.iter().all(|name| switch(name).is_some_and(|found| found.names == one.names))));
        let links = PAGES.iter().map(|page| page.link).chain(SWITCHES.iter().map(|switch| switch.link));
        for link in links {
            assert!(link.starts_with("prefs:root=") || link.starts_with("settings-navigation://com.apple.Settings."), "{link}");
        }
    }

    #[test]
    fn the_model_is_told_of_switches_that_are_there() {
        let (_, meaning) = SWITCH.manual[0];
        let (_, names) = meaning.split_once("it knows ").expect("a list");
        assert!(names.split(", ").all(|name| switch(name).is_some()), "{names}");
    }

    #[test]
    fn what_cuts_the_phone_off_is_asked_about() {
        let risk = |line: &str| (SWITCH.read)(line).and_then(|deed| deed.risk).map(|(risk, _)| risk);
        assert_eq!(risk("\"wifi\" off"), Some(Risk::Connection));
        assert_eq!(risk("\"Wi-Fi\" on"), Some(Risk::Setting));
        assert_eq!(risk("\"Uçak Modu\" on"), Some(Risk::Connection));
        assert_eq!(risk("\"Bluetooth\" off"), Some(Risk::Setting));
        assert_eq!((SWITCH.read)("\"Bluetooth\""), None);
        assert_eq!((SWITCH.read)("\"Bluetooth\" 1"), None);
    }
}
