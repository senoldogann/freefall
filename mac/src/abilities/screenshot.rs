//! A picture of the screen for the owner. What the model looks at is `picture`.

use super::{Ability, Saying, tell};
use crate::core::command::Command;
use crate::language::both;

pub const SCREENSHOT: Ability = Ability {
    verb: "screenshot",
    manual: &[("screenshot", "keep a picture of the screen in Fotoğraflar for the owner")],
    read: |rest| rest.is_empty().then(|| tell(Command::Screenshot, both("Ekran görüntüsü alınıyor", "Taking a screenshot"), both("Ekran görüntüsünü aldım.", "I took a screenshot."))),
    sayings: &[Saying {
        said: &["Ekran görüntüsü al", "Ekran görüntüsü çek", "Ekranın görüntüsünü al", "Ekranın görüntüsünü çek", "Ekran resmi al", "Ekran resmi çek", "Ekranın fotoğrafını çek", "Ekran fotoğrafı çek", "SS al"],
        lines: &["screenshot"],
    }],
    fillers: &["bir", "bu", "su"],
};
