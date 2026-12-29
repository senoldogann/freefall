//! How loud the phone is.

use super::level::{self, Level};
use super::{Ability, Deed, Saying, tell};
use crate::core::command::{Button, Command};
use crate::language::both;

pub const SOUND: Ability = Ability {
    verb: "sound",
    manual: &[("sound up", "louder; also: sound down, sound 40 for 40 %, sound 0 for none")],
    read,
    sayings: &[
        Saying { said: &["Sesi aç", "Sesini aç", "Sesi yükselt", "Sesini yükselt", "Sesi artır", "Sesi arttır", "Ses aç", "Sesi çoğalt"], lines: &["sound up"] },
        Saying { said: &["Sesi kıs", "Sesini kıs", "Sesi azalt", "Sesini azalt", "Sesi düşür", "Sesi alçalt", "Ses kıs"], lines: &["sound down"] },
        Saying { said: &["Sesi kapat", "Sesini kapat", "Sesi sıfırla", "Telefonu sustur"], lines: &["sound 0"] },
        Saying { said: &["Sesi sonuna kadar aç", "Sesi en yükseğe getir", "Sesi son ses yap", "Sesi fulle", "Sesi full yap"], lines: &["sound 100"] },
        Saying { said: &["Sesi yarıya indir", "Sesi yarıya getir", "Sesi yarıya düşür"], lines: &["sound 50"] },
        Saying { said: &["Sesi yüzde * yap", "Sesi yüzde * getir", "Sesi * yap", "Sesi yüzde *'e getir", "Sesi yüzde *'e ayarla"], lines: &["sound *1"] },
    ],
    fillers: &["biraz", "birazcik", "azicik", "telefonun", "telefonumun", "iyice", "daha"],
};

fn read(rest: &str) -> Option<Deed> {
    let level = level::read(rest)?;
    let presses = Command::Press(level::presses(level, Button::VolumeUp, Button::VolumeDown));
    Some(match level {
        Level::Up => tell(presses, both("Ses açılıyor", "Turning the volume up"), both("Sesi açtım.", "It is louder now.")),
        Level::Down => tell(presses, both("Ses kısılıyor", "Turning the volume down"), both("Sesi kıstım.", "It is quieter now.")),
        Level::Percent(0) => tell(presses, both("Ses kapatılıyor", "Turning the sound off"), both("Sesi kapattım.", "The sound is off.")),
        Level::Percent(percent) => tell(presses, both("Ses ayarlanıyor", "Setting the volume"), say!("Ses yüzde {percent}.", "Volume is at {percent} percent.")),
    })
}
