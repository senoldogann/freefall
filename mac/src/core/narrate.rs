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
        Action::Web(_) => Doing::Searching,
        Action::Open { .. } | Action::Find { .. } | Action::Home | Action::Back => Doing::Opening,
        Action::Tap(_) | Action::Hold(_) | Action::Set(..) | Action::Enter | Action::Touch(..) => Doing::Pressing,
        Action::Type(..) | Action::Fill(..) => Doing::Writing,
        Action::Wait | Action::Need(..) => Doing::Waiting,
        Action::Part(_) | Action::Schedule { .. } | Action::Unschedule(_) => Doing::Planning,
        Action::Order(..) | Action::Deed(_) => Doing::Phone,
        Action::Scroll(_) | Action::Top | Action::ReadOn(..) | Action::Keep(..) | Action::KeepValue(..) | Action::Expect(_) | Action::Look | Action::Picture | Action::AnswerValue(_) | Action::Answer(_) | Action::Done(_) | Action::Fail(_) => {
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
        Action::Open { app, .. } => format!("{app} açılıyor"),
        Action::Find { app, words } => format!("{app}: {} aranıyor", words.chars().take(40).collect::<String>()),
        Action::Tap(aim) | Action::Hold(aim) => with(aim, "seçiliyor", "Seçiliyor"),
        Action::Type(aim, _) => with(aim, "yazılıyor", "Yazılıyor"),
        Action::Fill(aim, ..) => with(aim, "kasadan yazılıyor", "Kasadan yazılıyor"),
        Action::Set(aim, value) => with(aim, &format!("{value} yapılıyor"), "Ayarlanıyor"),
        Action::Enter => "Onaylanıyor".into(),
        Action::Web(_) => "İnternete bakılıyor".into(),
        Action::Scroll(Direction::Down) => "Aşağıya bakılıyor".into(),
        Action::Scroll(Direction::Up) | Action::Top => "Yukarıya bakılıyor".into(),
        Action::ReadOn(..) => "Sayfa okunuyor".into(),
        Action::Back => "Geri dönülüyor".into(),
        Action::Home => "Ana ekrana dönülüyor".into(),
        Action::Wait => "Bekleniyor".into(),
        Action::Touch(..) => "Dokunuluyor".into(),
        Action::Part(_) => "Adımlara bölünüyor".into(),
        Action::Keep(..) | Action::KeepValue(..) => "Not alınıyor".into(),
        Action::Need(..) => "Seni bekliyor".into(),
        Action::Expect(_) | Action::Look | Action::Picture | Action::AnswerValue(_) => "Kontrol ediliyor".into(),
        Action::Schedule { .. } | Action::Unschedule(_) => "Plan yapılıyor".into(),
        Action::Deed(deed) => deed.doing.clone(),
        Action::Order(name, _) => match name.as_str() {
            "alarm" => "Alarm kuruluyor",
            "timer" => "Sayaç başlatılıyor",
            "remind" => "Listene ekleniyor",
            "event" => "Takvime ekleniyor",
            "agenda" => "Takvime bakılıyor",
            "alarms" => "Alarmlara bakılıyor",
            "silence" => "Alarm siliniyor",
            "phone" => "Telefona bakılıyor",
            _ => "Havaya bakılıyor",
        }
        .into(),
        Action::Answer(_) | Action::Done(_) | Action::Fail(_) => "Bitiriliyor".into(),
    }
}
