//! What the owner says in place of lifting a finger, about the page he looks at: "aşağı kaydır", "geri dön", "Devam'a bas". Nobody
//! has to think about where something is that he can see and calls by its name.

use std::sync::LazyLock;

use super::{Lines, Saying, Spoken, habits_for, spoken};
use crate::core::action;
use crate::core::guard::{self, Risk};
use crate::core::habit::{self, Fixed, Said};
use crate::core::screen::{Item, Role, Screen, begins_with, is_named};

/// He sees what they do, so there is nothing to tell him.
pub(super) const SAYINGS: &[Saying] = &[
    Saying { said: spoken(&["Geri", "Geri dön", "Geri git", "Geri gel", "Geri çık", "Önceki sayfaya dön", "Önceki ekrana dön"], &["back", "go back"]), lines: Lines::Same(&["back", "done \"\""]) },
    Saying { said: spoken(&["Aşağı kaydır", "Aşağı in", "Aşağı git", "Aşağı", "Aşağıya kaydır", "Aşağıya in", "Sayfayı kaydır", "Kaydır"], &["scroll down", "scroll", "go down"]), lines: Lines::Same(&["scroll down", "done \"\""]) },
    Saying { said: spoken(&["Yukarı kaydır", "Yukarı çık", "Yukarı git", "Yukarı", "Yukarıya kaydır", "Yukarıya çık"], &["scroll up", "go up"]), lines: Lines::Same(&["scroll up", "done \"\""]) },
    Saying { said: spoken(&["En başa dön", "En başa git", "En başa çık", "En üste çık", "En üste git", "En üste dön", "En yukarı çık", "Sayfanın başına dön", "Sayfanın başına git", "Sayfanın başına çık"], &["scroll to top", "go to top", "go back to top"]), lines: Lines::Same(&["scroll top", "done \"\""]) },
];

pub(super) const FILLERS: Spoken = spoken(&["biraz", "daha", "bir", "ekrani", "ekranda", "sayfada", "simdi"], &["the", "a", "little", "bit", "more", "page"]);

/// How he asks for something that has a name on the page.
const PRESSING: Spoken = spoken(
    &[
    "*'a bas", "*'a dokun", "*'a tıkla", "* düğmesine bas", "* tuşuna bas", "* butonuna bas", "* düğmesine dokun", "* tuşuna dokun", "* butonuna dokun", "* düğmesine tıkla", "* butonuna tıkla", "* yazısına bas", "* yazısına dokun",
    "*'ı seç", "* seçeneğini seç", "*'a gir", "*'a geç", "* sekmesine geç", "* sekmesine git", "* sekmesini aç", "* bölümüne git", "* bölümünü aç", "* sayfasını aç",
    ],
    &["tap *", "tap on *", "tap the *", "press *", "press on *", "press the *", "click *", "click on *", "select *", "tap * button", "tap the * button", "press * button", "press the * button", "open the * tab", "go to the * tab"],
);
const OPENING: Spoken = spoken(&["*'ı aç"], &["turn on *", "switch on *", "turn * on", "open *"]);
const CLOSING: Spoken = spoken(&["*'ı kapat"], &["turn off *", "switch off *", "turn * off"]);

static WAYS: LazyLock<[Vec<Fixed>; 3]> = LazyLock::new(|| [PRESSING, OPENING, CLOSING].map(|said| habits_for(said, &Lines::Same(&["tap \"*1\""]))));

/// The lines for a request that names one thing on this page and nothing else. A name that fits several things is left to somebody
/// who thinks.
pub fn at_hand(said: &str, screen: &Screen) -> Option<Vec<String>> {
    // in our own app and among his passwords only he presses
    if guard::is_closed(screen) {
        return None;
    }
    told_to_press(said, screen).unwrap_or_else(|| {
        // the name alone, if it is all that stands there
        let bare = said.trim_matches(|letter: char| letter.is_whitespace() || ".,!?".contains(letter));
        only(screen, |item| is_named(item, bare)).map(press)
    })
}

/// The same while he still speaks. Turkish names the thing first, so a name alone may be the beginning of anything.
pub fn is_told_to_press(said: &str, screen: &Screen) -> bool {
    !guard::is_closed(screen) && told_to_press(said, screen).flatten().is_some()
}

/// `None` if he does not say what to do with it.
fn told_to_press(said: &str, screen: &Screen) -> Option<Option<Vec<String>>> {
    let [pressing, opening, closing] = &*WAYS;
    let said = Said::new(said);
    let named = |habits: &[Fixed]| habit::recall_fixed(habits, &said, &[]).and_then(|(_, lines)| action::all_quoted(&lines[0]).pop());
    if let Some(name) = named(closing) {
        // of what is no switch nobody knows what closes it
        return Some(switch(&name, screen).map(|item| set(item, false)));
    }
    if let Some(name) = named(opening) {
        return Some(switch(&name, screen).map(|item| set(item, true)).or_else(|| called(&name, screen).map(press)));
    }
    if let Some(name) = named(pressing) {
        return Some(called(&name, screen).map(press));
    }
    None
}

/// What has this name, or begins with it as the row of a talk does. "Sil" is not "Sil: Helsinki": what cannot be undone is pressed only
/// under its own name, and nothing takes the place of a button of that name that cannot be pressed now.
fn called<'a>(name: &str, screen: &'a Screen) -> Option<&'a Item> {
    if screen.items.iter().any(|item| !item.is_enabled && is_named(item, name)) {
        return None;
    }
    let is_harmless = |item: &Item| guard::risk_of_item(item, screen).is_none_or(|risk| risk == Risk::Setting);
    only(screen, |item| is_named(item, name) || (begins_with(item, name) && is_harmless(item)))
}

fn switch<'a>(name: &str, screen: &'a Screen) -> Option<&'a Item> {
    let mut found = screen.items.iter().filter(|item| item.role == Role::Switch && item.is_enabled && is_named(item, name));
    found.next().filter(|_| found.next().is_none())
}

/// The one thing to press that is meant. A switch is turned only by whoever says which way. Where touching a row calls somebody or runs
/// something, "Ali'yi aç" may mean only a look, which has to be thought about.
fn only(screen: &Screen, is_meant: impl Fn(&Item) -> bool) -> Option<&Item> {
    let acts = guard::acts_at_a_touch(screen);
    let mut found = screen.items.iter().filter(|item| (!acts || item.role == Role::Tab) && !item.role.is_passive() && !item.role.takes_value() && item.is_enabled && is_meant(item));
    found.next().filter(|_| found.next().is_none())
}

fn press(item: &Item) -> Vec<String> {
    vec![format!("tap \"{}\"", written(&item.label)), "done \"\"".into()]
}

fn set(item: &Item, is_on: bool) -> Vec<String> {
    let label = written(&item.label);
    // the second line holds only if the switch has moved, and then nobody has to look
    vec![format!("set \"{label}\" \"{}\"", u8::from(is_on)), format!("expect \"{label}\""), "done \"\"".into()]
}

/// As it stands between the quotes of a line.
fn written(label: &str) -> String {
    label.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ax::ObjectRef;

    fn page(app: &str, items: &[(Role, &str, bool)]) -> Screen {
        let item = |(id, &(role, label, is_enabled)): (usize, &(Role, &str, bool))| Item {
            object: ObjectRef { pid: 1, id: id as u64, is_app: false },
            role,
            label: label.into(),
            value: String::new(),
            whole: None,
            is_selected: false,
            is_enabled,
            is_focused: false,
            is_web: false, is_answer: false,
            frame: Default::default(),
        };
        Screen { bundle_id: app.into(), items: items.iter().enumerate().map(item).collect(), ..Screen::default() }
    }

    fn first(said: &str, screen: &Screen) -> Option<String> {
        at_hand(said, screen).map(|lines| lines[0].clone())
    }

    #[test]
    fn where_a_touch_calls_somebody_nobody_is_called_by_mistake() {
        let row = (Role::Button, "Ali Yılmaz, cep, dün", true);
        let calls = page("com.apple.mobilephone", &[row, (Role::Tab, "Kişiler", true)]);
        for said in ["Ali'yi aç", "Ali'ye gir", "Ali'ye bas", "Ali Yılmaz, cep, dün"] {
            assert_eq!(first(said, &calls), None, "{said}");
        }
        assert_eq!(first("Kişiler'i aç", &calls).as_deref(), Some("tap \"Kişiler\""));
        // the calls of another app
        assert_eq!(first("Ali'yi aç", &page("net.whatsapp.WhatsApp", &[(Role::Title, "Aramalar", true), row])), None);
        // its talks only open
        assert_eq!(first("Ali'yi aç", &page("net.whatsapp.WhatsApp", &[(Role::Title, "Sohbetler", true), row])).as_deref(), Some("tap \"Ali Yılmaz, cep, dün\""));
    }

    #[test]
    fn what_cannot_be_undone_is_pressed_only_under_its_own_name() {
        let row = (Role::Button, "Sil: Helsinki", true);
        assert_eq!(first("Sil'e bas", &page("com.apple.weather", &[row])), None);
        assert_eq!(first("Sil'e bas", &page("com.apple.weather", &[row, (Role::Button, "Sil", true)])).as_deref(), Some("tap \"Sil\""));
        assert_eq!(first("Devam'a bas", &page("com.apple.weather", &[(Role::Button, "Devam", false), (Role::Button, "Devam et ve bitir", true)])), None);
    }
}
