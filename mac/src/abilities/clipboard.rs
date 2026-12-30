//! Texts for the owner to paste.

use super::{Ability, Deed, spoken, tell};
use crate::core::action::last_quoted;
use crate::core::command::Command;
use crate::language::both;

pub const COPY: Ability = Ability {
    verb: "copy",
    manual: &[("copy \"text\"", "put a text on the clipboard for the owner")],
    read,
    sayings: &[],
    fillers: spoken(&[], &[]),
};

fn read(rest: &str) -> Option<Deed> {
    last_quoted(rest).filter(|text| !text.is_empty()).map(|text| tell(Command::Copy(text), both("Kopyalanıyor", "Copying"), both("Kopyaladım.", "Copied.")))
}
