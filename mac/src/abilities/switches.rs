//! The switches of the app Ayarlar that people ask for, and whether an app may send notifications. The page opens, the switch is
//! turned and looked at once more, and the owner is back where he was.

use std::time::Duration;

use tokio::time::Instant;

use super::pages::{PAGE, is_meant, parts};
use super::{Ability, Deed, Saying, Trouble, Work};
use crate::ax::{self, Act, AxError};
use crate::core::action::all_quoted;
use crate::core::catalog::Catalog;
use crate::core::command::{self, Command};
use crate::core::guard::{Risk, SETTINGS};
use crate::core::screen::{self, Item, Role, has_reached};
use crate::ports::Device;

pub const SWITCH: Ability = Ability {
    verb: "switch",
    manual: &[(
        "switch \"Düşük Güç Modu\" on",
        "turn a setting, also off, and come back; it knows Wi-Fi, Bluetooth, Uçak Modu, Hücresel Veri, Kişisel Erişim Noktası, Düşük Güç Modu, Konum Servisleri, Sessiz Mod, True Tone, Night Shift, Otomatik Parlaklık, Hep Açık Ekran, Kalın Metin, El Feneri, Yönü Kilitle",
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
        Saying { said: &["Feneri yak", "El fenerini yak", "Fener yak"], lines: &["switch \"El Feneri\" on"] },
        Saying { said: &["Feneri söndür", "El fenerini söndür"], lines: &["switch \"El Feneri\" off"] },
        Saying { said: &["Ekranı döndürmeyi kilitle", "Ekranın dönmesini kapat", "Ekran dönmesin"], lines: &["switch \"Yönü Kilitle\" on"] },
        Saying { said: &["Ekranın dönmesini aç", "Ekran dönsün"], lines: &["switch \"Yönü Kilitle\" off"] },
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

pub struct Switch {
    names: &'static [&'static str],
    place: Place,
    /// Turned this way it may cut the phone off from this Mac.
    cuts: Option<bool>,
}

/// Where a switch is to be found.
enum Place {
    /// On the page behind a link, next to this label.
    Page { label: &'static str, link: &'static str },
    /// In Control Center, under the name that iOS uses for it itself.
    Controls { identifier: &'static str },
}

const fn switch_at(names: &'static [&'static str], label: &'static str, link: &'static str) -> Switch {
    Switch { names, place: Place::Page { label, link }, cuts: None }
}

const fn control(names: &'static [&'static str], identifier: &'static str) -> Switch {
    Switch { names, place: Place::Controls { identifier }, cuts: None }
}

/// Where the links and names come from is written on the pages of the settings.
const SWITCHES: &[Switch] = &[
    Switch { cuts: Some(false), ..switch_at(&["Wi-Fi", "Wifi", "Kablosuz Ağ"], "Wi-Fi", "prefs:root=WIFI") },
    switch_at(&["Bluetooth"], "Bluetooth", "prefs:root=Bluetooth"),
    Switch { cuts: Some(true), ..switch_at(&["Uçak Modu"], "Uçak Modu", "prefs:root=ROOT#AIRPLANE_MODE") },
    Switch { cuts: Some(false), ..switch_at(&["Hücresel Veri", "Mobil Veri", "Mobil İnternet"], "Hücresel Veri", "prefs:root=MOBILE_DATA_SETTINGS_ID") },
    switch_at(&["Kişisel Erişim Noktası", "Hotspot", "İnternet Paylaşımı"], "Diğerleri Katılabilsin", "prefs:root=INTERNET_TETHERING"),
    switch_at(&["Düşük Güç Modu", "Düşük Güç", "Pil Tasarrufu", "Pil Tasarruf Modu", "Pil Tasarrufu Modu", "Güç Tasarrufu", "Güç Tasarruf Modu", "Tasarruf Modu"], "Düşük Güç Modu", "settings-navigation://com.apple.Settings.Battery/POWER_MODE_SPECIFIER_IDENTIFIER"),
    switch_at(&["Konum Servisleri", "Konum", "GPS"], "Konum Servisleri", "prefs:root=Privacy&path=LOCATION"),
    switch_at(&["Sessiz Mod"], "Sessiz Mod", "prefs:root=Sounds"),
    switch_at(&["True Tone"], "True Tone", "prefs:root=DISPLAY#WHITE_BALANCE"),
    switch_at(&["Night Shift"], "Yarına Kadar Açık Bırak", "prefs:root=DISPLAY&path=BLUE_LIGHT_REDUCTION"),
    switch_at(&["Hep Açık Ekran", "Her Zaman Açık Ekran"], "Hep Açık Ekran", "prefs:root=DISPLAY&path=ALWAYS_ON#ALWAYS_ON"),
    switch_at(&["Otomatik Parlaklık"], "Otomatik Parlaklık", "settings-navigation://com.apple.Settings.Accessibility/DISPLAY_AND_TEXT#AUTO_BRIGHTNESS"),
    switch_at(&["Kalın Metin", "Kalın Yazı"], "Kalın Metin", "prefs:root=ACCESSIBILITY&path=DISPLAY_AND_TEXT#ENHANCE_TEXT_LEGIBILITY"),
    switch_at(&["Akıllı Tersine Çevir", "Ters Renkler"], "Akıllı Tersine Çevir", "prefs:root=ACCESSIBILITY&path=DISPLAY_AND_TEXT#SMART_INVERT"),
    switch_at(&["Klasik Tersine Çevir"], "Klasik Tersine Çevir", "prefs:root=ACCESSIBILITY&path=DISPLAY_AND_TEXT#CLASSIC_INVERT"),
    switch_at(&["Beyaz Noktayı Azalt"], "Beyaz Noktayı Azalt", "prefs:root=ACCESSIBILITY&path=DISPLAY_AND_TEXT#WHITE_POINT"),
    switch_at(&["Saydamlığı Azalt"], "Saydamlığı Azalt", "prefs:root=ACCESSIBILITY&path=DISPLAY_AND_TEXT#REDUCE_TRANSPARENCY"),
    switch_at(&["Hareketi Azalt"], "Hareketi Azalt", "prefs:root=ACCESSIBILITY&path=MOTION_TITLE#REDUCE_MOTION"),
    switch_at(&["AssistiveTouch"], "AssistiveTouch", "prefs:root=ACCESSIBILITY&path=TOUCH_REACHABILITY_TITLE/AIR_TOUCH_TITLE"),
    switch_at(&["Klavye Sesi", "Klavye Sesleri", "Tuş Sesleri", "Tuş Sesi"], "Ses", "settings-navigation://com.apple.Settings.Sounds/KEYBOARD_FEEDBACK"),
    control(&["El Feneri", "Fener", "El Feneri Işığı", "Flaş Işığı"], "flashlight"),
    control(&["Yönü Kilitle", "Yön Kilidi", "Ekran Döndürme Kilidi", "Döndürme Kilidi", "Dönme Kilidi", "Ekran Yönü Kilidi", "Dikey Kilit"], "orientation-lock"),
    switch_at(&["Klavye Titreşimi", "Tuş Titreşimi"], "Dokunuş", "settings-navigation://com.apple.Settings.Sounds/KEYBOARD_FEEDBACK"),
];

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

/// Whoever says "Bluetooth ayarları" means the page and not the switch.
pub fn switch(said: &str) -> Option<&'static Switch> {
    let (_, is_page) = parts(said);
    SWITCHES.iter().find(|switch| !is_page && switch.names.iter().any(|name| is_meant(name, said)))
}

/// So long a page may take to show its switches.
const TIME_TO_APPEAR: Duration = Duration::from_secs(3);
/// A switch that was pressed shows it within this time, or something asks first.
const TIME_TO_TURN: Duration = Duration::from_millis(1500);
const BETWEEN_LOOKS: Duration = Duration::from_millis(20);

pub async fn turn<D: Device>(name: &str, is_on: bool, phone: &mut D) -> Result<(), Trouble> {
    let Some(switch) = switch(name) else {
        return Err(Trouble::Refused(format!("no switch is known by the name {name}; go to its page and use set")));
    };
    match switch.place {
        Place::Page { label, link } => bring_to(link, label, is_on, phone).await,
        Place::Controls { identifier } => flip(identifier, is_on, phone).await,
    }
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
    let Some(item) = find(process, phone, TIME_TO_APPEAR, |item| screen::is_named(item, label)).await? else {
        return Err(Trouble::Refused(format!("the page shows no switch called {label}; look for it")));
    };
    if !has_reached(&item.value, wanted) {
        ax::act(phone.eyes(), item.object, Act::Press).await?;
        // iOS builds the row anew when it turns, so the switch from before tells nothing any more (seen on "Güç Modu", iOS 27.2)
        if find(process, phone, TIME_TO_TURN, |item| screen::is_named(item, label) && has_reached(&item.value, wanted)).await?.is_none() {
            return Err(Trouble::Refused(format!("{label} was pressed and still shows what it did before; iOS may be asking something")));
        }
    }
    phone.open(&before, None).await?;
    Ok(())
}

/// Turns a switch in Control Center, which lies over the app where the owner is and leaves him there.
async fn flip<D: Device>(identifier: &str, is_on: bool, phone: &mut D) -> Result<(), Trouble> {
    let root = ax::front_app(phone.eyes()).await?;
    let frame = ax::look_at(phone.eyes(), root).await?.frame;
    phone.perform(&Command::Show(command::Place::Controls)).await?;
    let start = Instant::now();
    let control = loop {
        let controls = ax::scan(phone.eyes(), frame, crate::agent::CONTROLS.0, crate::agent::CONTROLS.1).await?;
        if let Some(control) = controls.into_iter().find(|control| control.identifier == identifier) {
            break control;
        }
        if start.elapsed() > TIME_TO_APPEAR {
            return refuse(phone, "Control Center shows no such switch").await;
        }
        tokio::time::sleep(BETWEEN_LOOKS).await;
    };
    if control.value.is_empty() {
        return refuse(phone, "Control Center does not say whether it is on").await;
    }
    // of a torch that is on it says how bright it is, "Soluk", so whatever is not off is on
    let is_so = |value: &str| !["0", "Kapalı", "Off"].iter().any(|off| has_reached(value, off));
    if is_so(&control.value) != is_on {
        ax::act(phone.eyes(), control.object, Act::Press).await?;
        let start = Instant::now();
        while is_so(&ax::look_at(phone.eyes(), control.object).await?.value) != is_on {
            if start.elapsed() > TIME_TO_TURN {
                return refuse(phone, "it was pressed in Control Center and still shows what it did before").await;
            }
            tokio::time::sleep(BETWEEN_LOOKS).await;
        }
    }
    phone.perform(&Command::Show(command::Place::Home)).await?;
    Ok(())
}

/// Closes Control Center before saying that a switch could not be turned, so the owner is back where he was and whoever thinks
/// knows how to look again.
async fn refuse<D: Device>(phone: &mut D, reason: &str) -> Result<(), Trouble> {
    phone.perform(&Command::Show(command::Place::Home)).await?;
    Err(Trouble::Refused(format!("{reason}; write show controls to look there")))
}

/// The first switch like this on the page of the process, as soon as there is one. The app is asked itself: it has its page 0.4 s before
/// iOS says that it is in front (four pages, 2026-12-26).
async fn find<D: Device>(process: i64, phone: &D, patience: Duration, is_it: impl Fn(&Item) -> bool) -> Result<Option<Item>, Trouble> {
    let start = Instant::now();
    loop {
        let read = async { ax::walk(phone.eyes(), ax::app_by_process(phone.eyes(), process).await?).await };
        let elements = match read.await {
            // what is just coming has nothing to show
            Err(AxError::Refused { .. } | AxError::Archive(_)) => Vec::new(),
            elements => elements?,
        };
        let found = screen::encode("", &elements).items.into_iter().find(|item| item.role == Role::Switch && is_it(item));
        if found.is_some() || start.elapsed() > patience {
            return Ok(found);
        }
        tokio::time::sleep(BETWEEN_LOOKS).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever adds one is told here what does not fit.
    #[test]
    fn no_name_stands_for_two_switches() {
        assert!(SWITCHES.iter().all(|one| one.names.iter().all(|name| switch(name).is_some_and(|found| found.names == one.names))));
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
