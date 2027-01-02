//! What a step is, in a few words for the owner.

use super::action::{Action, Aim, Direction};
use super::screen::Screen;

/// What is being done, for the sign in the Dynamic Island.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Doing {
    Thinking,
    Searching,
    Opening,
    Pressing,
    Writing,
    Reading,
    Waiting,
    Planning,
    /// Something the phone does by itself, such as an alarm.
    Phone,
}

pub fn doing(action: &Action) -> Doing {
    match action {
        Action::Web(_) | Action::Help(..) => Doing::Searching,
        Action::Open { .. } | Action::Find { .. } | Action::Home | Action::Back => Doing::Opening,
        Action::Tap(_) | Action::Hold(_) | Action::Set(..) | Action::Enter | Action::Touch(..) => Doing::Pressing,
        Action::Type(..) | Action::Fill(..) => Doing::Writing,
        Action::Wait | Action::Need(..) => Doing::Waiting,
        Action::Part(_) | Action::Schedule { .. } | Action::Unschedule(_) | Action::PausePlan { .. } => Doing::Planning,
        Action::Order(..) | Action::Deed(_) => Doing::Phone,
        Action::Scroll(_) | Action::Top | Action::ReadOn(..) | Action::PictureOn(_) | Action::Keep(..) | Action::KeepValue(..) | Action::Expect(_) | Action::Look | Action::Picture | Action::AnswerValue(_) | Action::Answer(_) | Action::Done(_) | Action::Fail(_) => {
            Doing::Reading
        }
    }
}

pub fn narrate(action: &Action, seen: &Screen) -> String {
    let name = |aim: &Aim| match aim {
        Aim::Name(name) => Some(name.clone()),
        Aim::Number(number) => number.checked_sub(1).and_then(|index| seen.items.get(index)).map(|item| item.label.clone()),
    };
    let with = |aim: &Aim, what: &str, alone: &str| match name(aim).filter(|name| !name.is_empty()) {
        Some(name) => format!("{}: {what}", name.chars().take(40).collect::<String>()),
        None => alone.to_owned(),
    };
    match action {
        Action::Open { app, .. } => say!("{app} açılıyor", "Opening {app}"),
        Action::Find { app, words } => say!("{app}: {} aranıyor", "{app}: searching {}", words.chars().take(40).collect::<String>()),
        Action::Tap(aim) | Action::Hold(aim) => with(aim, &say!("seçiliyor", "selecting"), &say!("Seçiliyor", "Selecting")),
        Action::Type(aim, _) => with(aim, &say!("yazılıyor", "typing"), &say!("Yazılıyor", "Typing")),
        Action::Fill(aim, ..) => with(aim, &say!("kasadan yazılıyor", "filling in from the vault"), &say!("Kasadan yazılıyor", "Filling in from the vault")),
        Action::Set(aim, value) => with(aim, &say!("{value} yapılıyor", "setting to {value}"), &say!("Ayarlanıyor", "Setting")),
        Action::Enter => say!("Onaylanıyor", "Confirming"),
        Action::Web(_) | Action::Help(..) => say!("İnternete bakılıyor", "Looking on the internet"),
        Action::Scroll(Direction::Down) => say!("Aşağıya bakılıyor", "Looking further down"),
        Action::Scroll(Direction::Up) | Action::Top => say!("Yukarıya bakılıyor", "Looking further up"),
        Action::ReadOn(..) | Action::PictureOn(_) => say!("Sayfa okunuyor", "Reading the page"),
        Action::Back => say!("Geri dönülüyor", "Going back"),
        Action::Home => say!("Ana ekrana dönülüyor", "Going to the Home Screen"),
        Action::Wait => say!("Bekleniyor", "Waiting"),
        Action::Touch(..) => say!("Dokunuluyor", "Tapping"),
        Action::Part(_) => say!("Adımlara bölünüyor", "Splitting it into steps"),
        Action::Keep(..) | Action::KeepValue(..) => say!("Not alınıyor", "Taking a note"),
        Action::Need(..) => say!("Seni bekliyor", "Waiting for you"),
        Action::Expect(_) | Action::Look | Action::Picture | Action::AnswerValue(_) => say!("Kontrol ediliyor", "Checking"),
        Action::Schedule { .. } | Action::Unschedule(_) | Action::PausePlan { .. } => say!("Plan yapılıyor", "Planning"),
        Action::Deed(deed) => deed.doing.clone(),
        Action::Order(name, _) => match name.as_str() {
            "alarm" => say!("Alarm kuruluyor", "Setting the alarm"),
            "timer" => say!("Sayaç başlatılıyor", "Starting the timer"),
            "here" => say!("Yer kaydediliyor", "Saving the place"),
            "remind" => say!("Listene ekleniyor", "Adding to your list"),
            "event" => say!("Takvime ekleniyor", "Adding to your calendar"),
            "agenda" => say!("Takvime bakılıyor", "Checking your calendar"),
            "alarms" => say!("Alarmlara bakılıyor", "Checking your alarms"),
            "silence" => say!("Alarm siliniyor", "Deleting the alarm"),
            "phone" => say!("Telefona bakılıyor", "Checking the phone"),
            _ => say!("Havaya bakılıyor", "Checking the weather"),
        },
        Action::Answer(_) | Action::Done(_) | Action::Fail(_) => say!("Bitiriliyor", "Finishing"),
    }
}
