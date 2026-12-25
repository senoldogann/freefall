//! Dark and light.

use super::{Ability, Deed, Saying, tell};
use crate::core::command::Command;

pub const DARK: Ability = Ability {
    verb: "dark",
    manual: &[("dark on", "dark appearance everywhere; also: dark off")],
    read,
    sayings: &[
        Saying { said: &["Karanlık modu aç", "Karanlık moda geç", "Karanlık moda al", "Koyu modu aç", "Koyu moda geç", "Koyu temaya geç", "Karanlık temaya geç", "Karanlık görünüme geç"], lines: &["dark on"] },
        Saying { said: &["Karanlık modu kapat", "Karanlık moddan çık", "Koyu modu kapat", "Aydınlık modu aç", "Aydınlık moda geç", "Açık moda geç", "Açık temaya geç", "Aydınlık temaya geç", "Açık görünüme geç"], lines: &["dark off"] },
    ],
    fillers: &["telefonu", "telefonumu", "telefonda"],
};

fn read(rest: &str) -> Option<Deed> {
    Some(match rest {
        "on" => tell(Command::Dark(true), "Karanlık görünüme geçiliyor", "Karanlık görünüm açık."),
        "off" => tell(Command::Dark(false), "Aydınlık görünüme geçiliyor", "Karanlık görünüm kapalı."),
        _ => return None,
    })
}
