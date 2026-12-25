//! Texts for the owner to paste.

use super::{Ability, Deed, tell};
use crate::core::action::quoted;
use crate::core::command::Command;

pub const COPY: Ability = Ability {
    verb: "copy",
    manual: &[("copy \"text\"", "put a text on the clipboard for the owner")],
    read,
    sayings: &[],
    fillers: &[],
};

fn read(rest: &str) -> Option<Deed> {
    quoted(rest).filter(|(text, _)| !text.is_empty()).map(|(text, _)| tell(Command::Copy(text), "Kopyalanıyor", "Kopyaladım."))
}
