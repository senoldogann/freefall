//! How bright the screen is.

use super::level::{self, Level};
use super::{Ability, Deed, Saying, tell};
use crate::core::command::{Button, Command};
use crate::language::both;

pub const LIGHT: Ability = Ability {
    verb: "light",
    manual: &[("light up", "a brighter screen; also: light down, light 40")],
    read,
    sayings: &[
        Saying { said: &["Parlaklığı artır", "Parlaklığını artır", "Parlaklığı arttır", "Parlaklığını arttır", "Parlaklığı yükselt", "Parlaklığını yükselt", "Parlaklığı aç", "Ekranı aydınlat"], lines: &["light up"] },
        Saying { said: &["Parlaklığı azalt", "Parlaklığını azalt", "Parlaklığı düşür", "Parlaklığını düşür", "Parlaklığı kıs", "Parlaklığını kıs", "Ekranı karart"], lines: &["light down"] },
        Saying { said: &["Parlaklığı sonuna kadar aç", "Parlaklığı en yükseğe getir", "Parlaklığı fulle", "Parlaklığı full yap"], lines: &["light 100"] },
        Saying { said: &["Parlaklığı sonuna kadar kıs", "Parlaklığı en düşüğe getir", "Parlaklığı en aza indir"], lines: &["light 0"] },
        Saying { said: &["Parlaklığı yarıya indir", "Parlaklığı yarıya getir", "Parlaklığı yarıya düşür"], lines: &["light 50"] },
        Saying { said: &["Parlaklığı yüzde * yap", "Parlaklığı yüzde * getir", "Parlaklığı * yap", "Parlaklığı yüzde *'e getir", "Parlaklığı yüzde *'e ayarla"], lines: &["light *1"] },
    ],
    fillers: &["biraz", "birazcik", "azicik", "ekran", "ekranin", "telefonun", "telefonumun", "iyice", "daha"],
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
