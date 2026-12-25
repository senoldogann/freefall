//! Locking the phone, starting it anew and turning it off.

use super::{Ability, Deed, Saying, Work, tell};
use crate::core::command::Command;
use crate::core::guard::Risk;

pub const LOCK: Ability = Ability {
    verb: "lock",
    manual: &[("lock", "turn the screen off and lock the phone")],
    read: |rest| rest.is_empty().then(|| tell(Command::Lock, "Kilitleniyor", "Kilitledim.")),
    sayings: &[Saying { said: &["Telefonu kilitle", "Telefonumu kilitle", "Ekranı kilitle", "Ekranı kapat", "Kilitle"], lines: &["lock"] }],
    fillers: &["telefonun"],
};

/// The Mac cannot reach a phone that starts anew before somebody has typed the passcode, so he is asked each time.
pub const POWER: Ability = Ability {
    verb: "power",
    manual: &[("power restart", "start the phone anew; also: power off, which is not hanging up a call")],
    read: power,
    sayings: &[
        Saying { said: &["Telefonu yeniden başlat", "Telefonumu yeniden başlat", "Telefonu tekrar başlat", "Telefonu kapatıp aç", "Telefonu kapat aç", "Telefonu resetle"], lines: &["power restart"] },
        Saying { said: &["Telefonu tamamen kapat", "Telefonumu tamamen kapat"], lines: &["power off"] },
    ],
    fillers: &[],
};

fn power(rest: &str) -> Option<Deed> {
    let deed = |command: Command, what: &str, doing: &str, done: &str| Deed { work: Work::Tell(command), doing: doing.to_owned(), done: done.to_owned(), risk: Some((Risk::Connection, what.to_owned())) };
    Some(match rest {
        "restart" => deed(Command::Restart, "Telefonu yeniden başlat", "Yeniden başlatılıyor", "Telefonu yeniden başlatıyorum."),
        "off" => deed(Command::PowerOff, "Telefonu tamamen kapat", "Kapatılıyor", "Telefonu kapatıyorum."),
        _ => return None,
    })
}
