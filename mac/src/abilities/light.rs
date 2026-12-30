//! How bright the screen is.

use super::level::{self, Level};
use super::{Ability, Deed, Lines, Saying, spoken, tell};
use crate::core::command::{Button, Command};
use crate::language::both;

pub const LIGHT: Ability = Ability {
    verb: "light",
    manual: &[("light up", "a brighter screen; also: light down, light 40")],
    read,
    sayings: &[
        Saying { said: spoken(&["Parlaklığı artır", "Parlaklığını artır", "Parlaklığı arttır", "Parlaklığını arttır", "Parlaklığı yükselt", "Parlaklığını yükselt", "Parlaklığı aç", "Ekranı aydınlat"], &["increase brightness", "increase screen brightness", "raise brightness", "turn up brightness", "turn brightness up", "brightness up", "brighten screen", "make screen brighter"]), lines: Lines::Same(&["light up"]) },
        Saying { said: spoken(&["Parlaklığı azalt", "Parlaklığını azalt", "Parlaklığı düşür", "Parlaklığını düşür", "Parlaklığı kıs", "Parlaklığını kıs", "Ekranı karart"], &["decrease brightness", "decrease screen brightness", "lower brightness", "reduce brightness", "turn down brightness", "turn brightness down", "brightness down", "dim screen", "make screen darker", "make screen dimmer"]), lines: Lines::Same(&["light down"]) },
        Saying { said: spoken(&["Parlaklığı sonuna kadar aç", "Parlaklığı en yükseğe getir", "Parlaklığı fulle", "Parlaklığı full yap"], &["set brightness to maximum", "set brightness to max", "max brightness", "turn brightness all way up"]), lines: Lines::Same(&["light 100"]) },
        Saying { said: spoken(&["Parlaklığı sonuna kadar kıs", "Parlaklığı en düşüğe getir", "Parlaklığı en aza indir"], &["set brightness to minimum", "lowest brightness", "turn brightness all way down"]), lines: Lines::Same(&["light 0"]) },
        Saying { said: spoken(&["Parlaklığı yarıya indir", "Parlaklığı yarıya getir", "Parlaklığı yarıya düşür"], &["set brightness to half", "turn brightness down to half"]), lines: Lines::Same(&["light 50"]) },
        Saying { said: spoken(&["Parlaklığı yüzde * yap", "Parlaklığı yüzde * getir", "Parlaklığı * yap", "Parlaklığı yüzde *'e getir", "Parlaklığı yüzde *'e ayarla"], &["set brightness to *", "set brightness to * percent", "turn brightness to *", "turn brightness to * percent", "brightness * percent"]), lines: Lines::Same(&["light *1"]) },
    ],
    fillers: spoken(&["biraz", "birazcik", "azicik", "ekran", "ekranin", "telefonun", "telefonumun", "iyice", "daha"], &["the", "my", "a", "little", "bit"]),
};

fn read(rest: &str) -> Option<Deed> {
    let level = level::read(rest)?;
    let presses = Command::Press(level::presses(level, Button::LightUp, Button::LightDown));
    Some(match level {
        Level::Up => tell(presses, both("Ekran aydınlatılıyor", "Making the screen brighter"), both("Parlaklığı artırdım.", "The screen is brighter.")),
        Level::Down => tell(presses, both("Ekran karartılıyor", "Making the screen darker"), both("Parlaklığı azalttım.", "The screen is darker.")),
        Level::Percent(percent) => tell(presses, both("Parlaklık ayarlanıyor", "Setting the brightness"), say!("Parlaklık yüzde {percent}.", "Brightness is at {percent} percent.")),
    })
}
