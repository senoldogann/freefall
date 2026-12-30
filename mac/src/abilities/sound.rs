//! How loud the phone is.

use super::level::{self, Level};
use super::{Ability, Deed, Lines, Saying, spoken, tell};
use crate::core::command::{Button, Command};
use crate::language::both;

pub const SOUND: Ability = Ability {
    verb: "sound",
    manual: &[("sound up", "louder; also: sound down, sound 40 for 40 %, sound 0 for none")],
    read,
    sayings: &[
        Saying { said: spoken(&["Sesi aç", "Sesini aç", "Sesi yükselt", "Sesini yükselt", "Sesi artır", "Sesi arttır", "Ses aç", "Sesi çoğalt"], &["turn volume up", "turn up volume", "volume up", "increase volume", "raise volume", "louder", "make it louder"]), lines: Lines::Same(&["sound up"]) },
        Saying { said: spoken(&["Sesi kıs", "Sesini kıs", "Sesi azalt", "Sesini azalt", "Sesi düşür", "Sesi alçalt", "Ses kıs"], &["turn volume down", "turn down volume", "volume down", "lower volume", "decrease volume", "quieter", "make it quieter"]), lines: Lines::Same(&["sound down"]) },
        Saying { said: spoken(&["Sesi kapat", "Sesini kapat", "Sesi sıfırla", "Telefonu sustur"], &["mute", "mute phone", "mute sound", "turn sound off", "turn off sound"]), lines: Lines::Same(&["sound 0"]) },
        Saying { said: spoken(&["Sesi sonuna kadar aç", "Sesi en yükseğe getir", "Sesi son ses yap", "Sesi fulle", "Sesi full yap"], &["turn volume all way up", "set volume to maximum", "set volume to max", "max volume"]), lines: Lines::Same(&["sound 100"]) },
        Saying { said: spoken(&["Sesi yarıya indir", "Sesi yarıya getir", "Sesi yarıya düşür"], &["set volume to half", "turn volume down to half"]), lines: Lines::Same(&["sound 50"]) },
        Saying { said: spoken(&["Sesi yüzde * yap", "Sesi yüzde * getir", "Sesi * yap", "Sesi yüzde *'e getir", "Sesi yüzde *'e ayarla"], &["set volume to *", "set volume to * percent", "turn volume to *", "turn volume to * percent", "volume * percent"]), lines: Lines::Same(&["sound *1"]) },
    ],
    fillers: spoken(&["biraz", "birazcik", "azicik", "telefonun", "telefonumun", "iyice", "daha"], &["the", "my", "a", "little", "bit"]),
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
