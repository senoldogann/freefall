//! What the owner says in place of lifting a finger, about the page he looks at: "aşağı kaydır", "geri dön", "Devam'a bas". Nobody
//! has to think about where something is that he can see and calls by its name.

use std::sync::LazyLock;

use super::{Saying, habits_for};
use crate::core::action;
use crate::core::guard;
use crate::core::habit::{self, Habit};
use crate::core::screen::{Item, Role, Screen, begins_with, is_named};

/// He sees what they do, so there is nothing to tell him.
pub(super) const SAYINGS: &[Saying] = &[
    Saying { said: &["Geri", "Geri dön", "Geri git", "Geri gel", "Geri çık", "Önceki sayfaya dön", "Önceki ekrana dön"], lines: &["back", "done \"\""] },
    Saying { said: &["Aşağı kaydır", "Aşağı in", "Aşağı git", "Aşağı", "Aşağıya kaydır", "Aşağıya in", "Sayfayı kaydır", "Kaydır"], lines: &["scroll down", "done \"\""] },
    Saying { said: &["Yukarı kaydır", "Yukarı çık", "Yukarı git", "Yukarı", "Yukarıya kaydır", "Yukarıya çık"], lines: &["scroll up", "done \"\""] },
    Saying { said: &["En başa dön", "En başa git", "En başa çık", "En üste çık", "En üste git", "En üste dön", "En yukarı çık", "Sayfanın başına dön", "Sayfanın başına git", "Sayfanın başına çık"], lines: &["scroll top", "done \"\""] },
];

pub(super) const FILLERS: &[&str] = &["biraz", "daha", "bir", "ekrani", "ekranda", "sayfada", "simdi"];

/// How he asks for something that has a name on the page.
const PRESSING: &[&str] = &[
    "*'a bas", "*'a dokun", "*'a tıkla", "* düğmesine bas", "* tuşuna bas", "* butonuna bas", "* düğmesine dokun", "* tuşuna dokun", "* butonuna dokun", "* düğmesine tıkla", "* butonuna tıkla", "* yazısına bas", "* yazısına dokun",
    "*'ı seç", "* seçeneğini seç", "*'a gir", "*'a geç", "* sekmesine geç", "* sekmesine git", "* sekmesini aç", "* bölümüne git", "* bölümünü aç", "* sayfasını aç",
];
const OPENING: &[&str] = &["*'ı aç"];
const CLOSING: &[&str] = &["*'ı kapat"];

static WAYS: LazyLock<[Vec<Habit>; 3]> = LazyLock::new(|| [PRESSING, OPENING, CLOSING].map(|said| habits_for(said, &["tap \"*1\""])));

/// The lines for a request that names one thing on this page and nothing else. A name that fits several things is left to somebody
/// who thinks.
pub fn at_hand(said: &str, screen: &Screen) -> Option<Vec<String>> {
    // in our own app and among his passwords only he presses
    if guard::is_closed(screen) {
        return None;
    }
    let [pressing, opening, closing] = &*WAYS;
    let named = |habits: &[Habit]| habit::recall(habits, said, &[]).and_then(|(_, lines)| action::all_quoted(&lines[0]).pop());
    if let Some(name) = named(closing) {
        // of what is no switch nobody knows what closes it
        return switch(&name, screen).map(|item| set(item, false));
    }
    if let Some(name) = named(opening) {
        return switch(&name, screen).map(|item| set(item, true)).or_else(|| only(screen, |item| has_that_name(item, &name)).map(press));
    }
    if let Some(name) = named(pressing) {
        return only(screen, |item| has_that_name(item, &name)).map(press);
    }
    // the name alone, if it is all that stands there
    let bare = said.trim_matches(|letter: char| letter.is_whitespace() || ".,!?".contains(letter));
    only(screen, |item| is_named(item, bare)).map(press)
}

fn has_that_name(item: &Item, name: &str) -> bool {
    is_named(item, name) || begins_with(item, name)
}

fn switch<'a>(name: &str, screen: &'a Screen) -> Option<&'a Item> {
    let mut found = screen.items.iter().filter(|item| item.role == Role::Switch && item.is_enabled && is_named(item, name));
    found.next().filter(|_| found.next().is_none())
}

/// The one thing to press that is meant. A switch is turned only by whoever says which way.
fn only(screen: &Screen, is_meant: impl Fn(&Item) -> bool) -> Option<&Item> {
    let mut found = screen.items.iter().filter(|item| !item.role.is_passive() && !item.role.takes_value() && item.is_enabled && is_meant(item));
    found.next().filter(|_| found.next().is_none())
}

fn press(item: &Item) -> Vec<String> {
    vec![format!("tap \"{}\"", written(&item.label)), "done \"\"".into()]
}

fn set(item: &Item, is_on: bool) -> Vec<String> {
    vec![format!("set \"{}\" \"{}\"", written(&item.label), u8::from(is_on)), "done \"\"".into()]
}

/// As it stands between the quotes of a line.
fn written(label: &str) -> String {
    label.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}
