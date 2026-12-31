//! The switches of the app Ayarlar that people ask for, and whether an app may send notifications. The page opens, the switch is
//! turned and looked at once more, and the owner is back where he was.

use std::sync::LazyLock;
use std::time::Duration;

use tokio::time::Instant;

use super::pages::{Name, Names, PAGE};
use super::{Ability, Deed, Lines, Saying, Trouble, Work, spoken};
use crate::ax::{self, Act, AxError};
use crate::core::action::all_quoted;
use crate::core::catalog::Catalog;
use crate::core::command::{self, Command};
use crate::core::guard::{Risk, SETTINGS};
use crate::core::screen::{self, Item, Role, has_reached};
use crate::language::{Both, Language, both};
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
        let title = known.map_or(name.as_str(), |switch| switch.names()[0]);
        let risk = known.map(|switch| if switch.cuts == Some(is_on) { Risk::Connection } else { Risk::Setting });
        let (doing, done, order) = if is_on {
            (say!("{title} açılıyor", "Turning {title} on"), say!("{title} açık.", "{title} is on."), say!("{title}: aç", "{title}: turn on"))
        } else {
            (say!("{title} kapatılıyor", "Turning {title} off"), say!("{title} kapalı.", "{title} is off."), say!("{title}: kapat", "{title}: turn off"))
        };
        Some(Deed { doing, done, risk: risk.map(|risk| (risk, order)), work: Work::Switch(name, is_on) })
    },
    sayings: &[
        Saying { said: spoken(&["* aç", "*'i aç", "* etkinleştir", "*'i etkinleştir", "*'i çalıştır", "*'e geç", "*'e al", "Telefonu *'e al"], &["turn on *", "turn * on", "switch on *", "switch * on", "enable *", "* on"]), lines: Lines::Same(&["switch \"*1\" on"]) },
        Saying { said: spoken(&[], &["turn on always on display", "turn always on display on", "enable always on display"]), lines: Lines::Same(&["switch \"Always On Display\" on"]) },
        Saying { said: spoken(&["* kapat", "*'i kapat", "* devre dışı bırak", "*'i devre dışı bırak", "*'i etkisizleştir", "*'den çık", "Telefonu *'den çıkar"], &["turn off *", "turn * off", "switch off *", "switch * off", "disable *", "* off"]), lines: Lines::Same(&["switch \"*1\" off"]) },
        Saying { said: spoken(&[], &["turn off always on display", "turn always on display off", "disable always on display"]), lines: Lines::Same(&["switch \"Always On Display\" off"]) },
        Saying { said: spoken(&["Feneri yak", "El fenerini yak", "Fener yak"], &[]), lines: Lines::Each(spoken(&["switch \"El Feneri\" on"], &["switch \"Flashlight\" on"])) },
        Saying { said: spoken(&["Feneri söndür", "El fenerini söndür"], &[]), lines: Lines::Each(spoken(&["switch \"El Feneri\" off"], &["switch \"Flashlight\" off"])) },
        Saying { said: spoken(&["Ekranı döndürmeyi kilitle", "Ekranın dönmesini kapat", "Ekran dönmesin"], &["lock rotation", "lock screen rotation"]), lines: Lines::Each(spoken(&["switch \"Yönü Kilitle\" on"], &["switch \"Lock Rotation\" on"])) },
        Saying { said: spoken(&["Ekranın dönmesini aç", "Ekran dönsün"], &["unlock rotation", "unlock screen rotation"]), lines: Lines::Each(spoken(&["switch \"Yönü Kilitle\" off"], &["switch \"Lock Rotation\" off"])) },
        Saying { said: spoken(&["Telefonu sessize al", "Sessize al"], &["silence phone", "put phone on silent", "set phone to silent"]), lines: Lines::Each(spoken(&["switch \"Sessiz Mod\" on"], &["switch \"Silent Mode\" on"])) },
        Saying { said: spoken(&["Telefonu sessizden çıkar", "Sessizden çıkar", "Sessizden çık"], &["take phone off silent"]), lines: Lines::Each(spoken(&["switch \"Sessiz Mod\" off"], &["switch \"Silent Mode\" off"])) },
    ],
    // "my" may stand wherever "the" may
    fillers: spoken(PAGE.fillers.turkish, &["the", "my"]),
};

pub const NOTIFICATIONS: Ability = Ability {
    verb: "notifications",
    manual: &[("notifications \"WhatsApp\" off", "let an app send no notifications any more; also on")],
    read: |rest| {
        let (app, is_on) = name_and_state(rest)?;
        let (doing, done, order) = if is_on {
            (say!("{app} bildirimleri açılıyor", "Turning notifications from {app} on"), say!("{app} bildirimleri açık.", "Notifications from {app} are on."), say!("{app} bildirimleri: açık", "Notifications from {app}: on"))
        } else {
            (say!("{app} bildirimleri kapatılıyor", "Turning notifications from {app} off"), say!("{app} bildirimleri kapalı.", "Notifications from {app} are off."), say!("{app} bildirimleri: kapalı", "Notifications from {app}: off"))
        };
        Some(Deed { doing, done, risk: Some((Risk::Setting, order)), work: Work::Notifications(app, is_on) })
    },
    sayings: &[
        Saying { said: spoken(&["* bildirimlerini kapat", "*'in bildirimlerini kapat", "*'den gelen bildirimleri kapat", "* uygulamasının bildirimlerini kapat"], &["turn off notifications from *", "turn off notifications for *", "turn off * notifications", "turn * notifications off", "disable notifications from *", "disable notifications for *", "disable * notifications", "stop notifications from *", "stop getting notifications from *", "stop * notifications", "mute notifications from *", "mute notifications for *", "mute * notifications", "block notifications from *"]), lines: Lines::Same(&["notifications \"*1\" off"]) },
        Saying { said: spoken(&["* bildirimlerini aç", "*'in bildirimlerini aç", "* uygulamasının bildirimlerini aç"], &["turn on notifications from *", "turn on notifications for *", "turn on * notifications", "turn * notifications on", "enable notifications from *", "enable notifications for *", "enable * notifications", "allow notifications from *", "allow * notifications"]), lines: Lines::Same(&["notifications \"*1\" on"]) },
    ],
    fillers: PAGE.fillers,
};

pub struct Switch {
    turkish: &'static [&'static str],
    english: &'static [&'static str],
    place: Place,
    /// Turned this way it may cut the phone off from this Mac.
    cuts: Option<bool>,
}

impl Switch {
    fn names(&self) -> &'static [&'static str] {
        match Language::now() {
            Language::Turkish => self.turkish,
            Language::English => self.english,
        }
    }
}

/// Where a switch is to be found.
enum Place {
    /// On the page behind a link, next to this label.
    Page { label: Both, link: &'static str },
    /// In Control Center, under the name that iOS uses for it itself.
    Controls { identifier: &'static str },
}

const fn switch_at(turkish: &'static [&'static str], english: &'static [&'static str], label: Both, link: &'static str) -> Switch {
    Switch { turkish, english, place: Place::Page { label, link }, cuts: None }
}

const fn control(turkish: &'static [&'static str], english: &'static [&'static str], identifier: &'static str) -> Switch {
    Switch { turkish, english, place: Place::Controls { identifier }, cuts: None }
}

/// Where the links and names come from is written on the pages of the settings.
const SWITCHES: &[Switch] = &[
    Switch { cuts: Some(false), ..switch_at(&["Wi-Fi", "Wifi", "Kablosuz Ağ"], &["Wi-Fi", "Wifi"], both("Wi-Fi", "Wi-Fi"), "prefs:root=WIFI") },
    switch_at(&["Bluetooth"], &["Bluetooth"], both("Bluetooth", "Bluetooth"), "prefs:root=Bluetooth"),
    Switch { cuts: Some(true), ..switch_at(&["Uçak Modu"], &["Airplane Mode", "Flight Mode"], both("Uçak Modu", "Airplane Mode"), "prefs:root=ROOT#AIRPLANE_MODE") },
    Switch { cuts: Some(false), ..switch_at(&["Hücresel Veri", "Mobil Veri", "Mobil İnternet"], &["Cellular Data", "Mobile Data"], both("Hücresel Veri", "Cellular Data"), "prefs:root=MOBILE_DATA_SETTINGS_ID") },
    switch_at(&["Kişisel Erişim Noktası", "Hotspot", "İnternet Paylaşımı"], &["Personal Hotspot", "Hotspot"], both("Diğerleri Katılabilsin", "Allow Others to Join"), "prefs:root=INTERNET_TETHERING"),
    switch_at(&["Düşük Güç Modu", "Düşük Güç", "Pil Tasarrufu", "Pil Tasarruf Modu", "Pil Tasarrufu Modu", "Güç Tasarrufu", "Güç Tasarruf Modu", "Tasarruf Modu"], &["Low Power Mode", "Low Power", "Battery Saver"], both("Düşük Güç Modu", "Low Power Mode"), "settings-navigation://com.apple.Settings.Battery/POWER_MODE_SPECIFIER_IDENTIFIER"),
    switch_at(&["Konum Servisleri", "Konum", "GPS"], &["Location Services", "Location", "GPS"], both("Konum Servisleri", "Location Services"), "prefs:root=Privacy&path=LOCATION"),
    switch_at(&["Sessiz Mod"], &["Silent Mode"], both("Sessiz Mod", "Silent Mode"), "prefs:root=Sounds"),
    switch_at(&["True Tone"], &["True Tone"], both("True Tone", "True Tone"), "prefs:root=DISPLAY#WHITE_BALANCE"),
    switch_at(&["Night Shift"], &["Night Shift"], both("Yarına Kadar Açık Bırak", "Manually Enable Until Tomorrow"), "prefs:root=DISPLAY&path=BLUE_LIGHT_REDUCTION"),
    switch_at(&["Hep Açık Ekran", "Her Zaman Açık Ekran"], &["Always On Display"], both("Hep Açık Ekran", "Always On Display"), "prefs:root=DISPLAY&path=ALWAYS_ON#ALWAYS_ON"),
    switch_at(&["Otomatik Parlaklık"], &["Auto-Brightness", "Automatic Brightness"], both("Otomatik Parlaklık", "Auto-Brightness"), "settings-navigation://com.apple.Settings.Accessibility/DISPLAY_AND_TEXT#AUTO_BRIGHTNESS"),
    switch_at(&["Kalın Metin", "Kalın Yazı"], &["Bold Text"], both("Kalın Metin", "Bold Text"), "prefs:root=ACCESSIBILITY&path=DISPLAY_AND_TEXT#ENHANCE_TEXT_LEGIBILITY"),
    switch_at(&["Akıllı Tersine Çevir", "Ters Renkler"], &["Smart Invert", "Invert Colors"], both("Akıllı Tersine Çevir", "Smart Invert"), "prefs:root=ACCESSIBILITY&path=DISPLAY_AND_TEXT#SMART_INVERT"),
    switch_at(&["Klasik Tersine Çevir"], &["Classic Invert"], both("Klasik Tersine Çevir", "Classic Invert"), "prefs:root=ACCESSIBILITY&path=DISPLAY_AND_TEXT#CLASSIC_INVERT"),
    switch_at(&["Beyaz Noktayı Azalt"], &["Reduce White Point"], both("Beyaz Noktayı Azalt", "Reduce White Point"), "prefs:root=ACCESSIBILITY&path=DISPLAY_AND_TEXT#WHITE_POINT"),
    switch_at(&["Saydamlığı Azalt"], &["Reduce Transparency"], both("Saydamlığı Azalt", "Reduce Transparency"), "prefs:root=ACCESSIBILITY&path=DISPLAY_AND_TEXT#REDUCE_TRANSPARENCY"),
    switch_at(&["Hareketi Azalt"], &["Reduce Motion"], both("Hareketi Azalt", "Reduce Motion"), "prefs:root=ACCESSIBILITY&path=MOTION_TITLE#REDUCE_MOTION"),
    switch_at(&["AssistiveTouch"], &["AssistiveTouch"], both("AssistiveTouch", "AssistiveTouch"), "prefs:root=ACCESSIBILITY&path=TOUCH_REACHABILITY_TITLE/AIR_TOUCH_TITLE"),
    switch_at(&["Klavye Sesi", "Klavye Sesleri", "Tuş Sesleri", "Tuş Sesi"], &["Keyboard Sound", "Keyboard Sounds", "Keyboard Clicks"], both("Ses", "Sound"), "settings-navigation://com.apple.Settings.Sounds/KEYBOARD_FEEDBACK"),
    control(&["El Feneri", "Fener", "El Feneri Işığı", "Flaş Işığı"], &["Flashlight", "Torch"], "flashlight"),
    control(&["Yönü Kilitle", "Yön Kilidi", "Ekran Döndürme Kilidi", "Döndürme Kilidi", "Dönme Kilidi", "Ekran Yönü Kilidi", "Dikey Kilit"], &["Lock Rotation", "Orientation Lock", "Portrait Orientation Lock", "Rotation Lock"], "orientation-lock"),
    switch_at(&["Klavye Titreşimi", "Tuş Titreşimi"], &["Keyboard Haptics", "Keyboard Haptic", "Keyboard Vibration"], both("Dokunuş", "Haptic"), "settings-navigation://com.apple.Settings.Sounds/KEYBOARD_FEEDBACK"),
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

static NAMES: LazyLock<Names<&'static Switch>> = LazyLock::new(|| Names::of(SWITCHES.iter().map(|switch| (switch, switch.turkish, switch.english))));

/// Whoever says "Bluetooth ayarları" means the page and not the switch.
pub fn switch(said: &str) -> Option<&'static Switch> {
    let language = Language::now();
    let said = Name::read(said, language);
    if said.is_page {
        return None;
    }
    NAMES.find(&said, language)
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
        Place::Page { label, link } => bring_to(link, label.now(), is_on, phone).await,
        Place::Controls { identifier } => flip(identifier, is_on, phone).await,
    }
}

pub async fn let_notify<D: Device>(app: &str, is_on: bool, phone: &mut D, catalog: &Catalog) -> Result<(), Trouble> {
    let Some(app) = catalog.find(app) else { return Err(Trouble::Refused(format!("there is no app called {app}"))) };
    bring_to(&format!("prefs:root=NOTIFICATIONS_ID&path={}", app.bundle_id), both("Bildirimlere İzin Ver", "Allow Notifications").now(), is_on, phone).await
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
pub(super) fn every_name() -> impl Iterator<Item = &'static str> {
    SWITCHES.iter().flat_map(|switch| switch.turkish.iter().chain(switch.english)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::abilities::pages::as_before;

    /// Whoever adds one is told here what does not fit.
    #[test]
    fn no_name_stands_for_two_switches() {
        let is_it_alone = |one: &Switch| !one.names().is_empty() && one.names().iter().all(|name| switch(name).is_some_and(|found| found.names() == one.names()));
        for language in [Language::Turkish, Language::English] {
            assert!(language.within(|| SWITCHES.iter().all(is_it_alone)));
        }
    }

    #[test]
    fn a_switch_is_found_as_it_was_when_every_name_was_read_each_time() {
        let which = |found: Option<&Switch>| found.map(|switch| (switch.turkish, switch.english));
        let before = |said: &str| {
            let (_, is_page) = as_before::parts(said);
            SWITCHES.iter().find(|switch| !is_page && switch.names().iter().any(|name| as_before::is_meant(name, said)))
        };
        for language in [Language::Turkish, Language::English] {
            language.within(|| {
                for said in as_before::sentences() {
                    assert_eq!(which(switch(&said)), which(before(&said)), "{language:?} {said:?}");
                }
            });
        }
    }

    #[test]
    fn a_switch_is_found_the_same_the_thousandth_time_and_after_200_words() {
        let long = "komşunun köpeği ".repeat(100);
        for _ in 0..1000 {
            assert_eq!(switch("Wi-Fi'ı").map(|switch| switch.turkish[0]), Some("Wi-Fi"));
            assert!(switch("komşunun köpeğini").is_none());
        }
        for said in [long.clone(), format!("{long}ayarları"), format!("{long}Bluetooth"), format!("Bluetooth {long}")] {
            assert!(switch(&said).is_none(), "{said}");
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
