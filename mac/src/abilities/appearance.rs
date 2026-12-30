//! How everything on the screen looks. iOS changes it at once and in every app, and no page of the settings opens for it.

use super::{Ability, Deed, Lines, Saying, Spoken, spoken, tell};
use crate::core::command::{Command, Look, TextSize};
use crate::language::{Both, both};

const PHONE: Spoken = spoken(
    &["telefonu", "telefonumu", "telefonda", "telefonun", "telefonumun", "telefondaki", "telefonumdaki", "ekrandaki", "tum", "butun", "biraz", "daha", "tekrar", "yeniden"],
    &["the", "my", "a", "little", "bit"],
);

pub const DARK: Ability = Ability {
    verb: "dark",
    manual: &[("dark on", "dark appearance everywhere; also: dark off")],
    read: |rest| {
        Some(match rest {
            "on" => tell(Command::Look(Look::Dark, true), both("Karanlık görünüme geçiliyor", "Switching to Dark Mode"), both("Karanlık görünüm açık.", "Dark Mode is on.")),
            "off" => tell(Command::Look(Look::Dark, false), both("Aydınlık görünüme geçiliyor", "Switching to Light Mode"), both("Karanlık görünüm kapalı.", "Dark Mode is off.")),
            _ => return None,
        })
    },
    sayings: &[
        Saying { said: spoken(&["Karanlık modu aç", "Karanlık moda geç", "Karanlık moda al", "Karanlık moda geçir", "Koyu modu aç", "Koyu moda geç", "Koyu temaya geç", "Karanlık temaya geç", "Karanlık görünüme geç"], &["dark mode on", "turn on dark mode", "turn dark mode on", "enable dark mode", "switch to dark mode", "use dark mode"]), lines: Lines::Same(&["dark on"]) },
        Saying { said: spoken(&["Karanlık modu kapat", "Karanlık moddan çık", "Koyu modu kapat", "Aydınlık modu aç", "Aydınlık moda geç", "Açık moda geç", "Açık temaya geç", "Aydınlık temaya geç", "Açık görünüme geç"], &["dark mode off", "turn off dark mode", "turn dark mode off", "disable dark mode", "light mode on", "turn on light mode", "switch to light mode", "use light mode"]), lines: Lines::Same(&["dark off"]) },
    ],
    fillers: PHONE,
};

pub const TEXT: Ability = Ability {
    verb: "text",
    manual: &[("text bigger", "the size of the letters in every app; also: text smaller, text usual, text biggest")],
    read: |rest| {
        let (size, doing, done) = match rest {
            "bigger" => (TextSize::Bigger, both("Yazılar büyüyor", "Making text bigger"), both("Yazılar büyüdü.", "Text is bigger.")),
            "smaller" => (TextSize::Smaller, both("Yazılar küçülüyor", "Making text smaller"), both("Yazılar küçüldü.", "Text is smaller.")),
            "usual" => (TextSize::Usual, both("Yazılar normal boya dönüyor", "Setting text to its usual size"), both("Yazılar normal boyda.", "Text is at its usual size.")),
            "biggest" => (TextSize::Biggest, both("Yazılar büyüyor", "Making text bigger"), both("Yazılar en büyük boyda.", "Text is at its biggest.")),
            _ => return None,
        };
        Some(tell(Command::Text(size), doing, done))
    },
    sayings: &[
        Saying { said: spoken(&["Yazıları büyüt", "Yazıyı büyüt", "Yazı boyutunu büyüt", "Yazı boyutunu artır", "Yazı tipini büyüt", "Yazı tipi boyutunu büyüt", "Yazı tipi boyutunu artır", "Metni büyüt", "Metin boyutunu büyüt", "Harfleri büyüt", "Yazılar çok küçük"], &["make text bigger", "make text larger", "make font bigger", "make font larger", "increase text size", "increase font size", "bigger text", "larger text", "text is too small"]), lines: Lines::Same(&["text bigger"]) },
        Saying { said: spoken(&["Yazıları küçült", "Yazıyı küçült", "Yazı boyutunu küçült", "Yazı boyutunu azalt", "Yazı boyutunu düşür", "Yazı tipini küçült", "Yazı tipi boyutunu küçült", "Metni küçült", "Metin boyutunu küçült", "Harfleri küçült", "Yazılar çok büyük"], &["make text smaller", "make font smaller", "decrease text size", "decrease font size", "reduce text size", "reduce font size", "smaller text", "text is too big"]), lines: Lines::Same(&["text smaller"]) },
        Saying { said: spoken(&["Yazıları normal yap", "Yazı boyutunu normal yap", "Yazı boyutunu normale döndür", "Yazıları normale döndür"], &["reset text size", "set text size back to normal", "make text normal size"]), lines: Lines::Same(&["text usual"]) },
        Saying { said: spoken(&["Yazıları en büyük yap", "Yazı boyutunu en büyük yap", "Yazıları sonuna kadar büyüt"], &["make text biggest", "make text as big as possible", "biggest text"]), lines: Lines::Same(&["text biggest"]) },
    ],
    fillers: PHONE,
};

/// The word for each in a line, and what the owner reads while it comes, when it is there and when it is gone.
const LOOKS: [(&str, Look, Both, Both, Both); 4] = [
    ("gray", Look::Gray, both("Renkler ayarlanıyor", "Changing the colors"), both("Ekran siyah beyaz.", "The screen is black and white."), both("Ekran yine renkli.", "The screen has its colors back.")),
    ("calm", Look::LessMotion, both("Hareket ayarlanıyor", "Changing the motion"), both("Hareketi azalttım.", "There is less motion now."), both("Animasyonlar yine açık.", "Animations are back on.")),
    ("solid", Look::LessTransparency, both("Saydamlık ayarlanıyor", "Changing the transparency"), both("Saydamlığı azalttım.", "There is less transparency now."), both("Saydamlık yine açık.", "Transparency is back on.")),
    ("contrast", Look::MoreContrast, both("Kontrast ayarlanıyor", "Changing the contrast"), both("Kontrastı artırdım.", "There is more contrast now."), both("Kontrast yine normal.", "Contrast is back to normal.")),
];

pub const DISPLAY: Ability = Ability {
    verb: "display",
    manual: &[("display gray on", "no colours; also: calm for less motion, solid for less transparency, contrast for more of it, and off for each")],
    read: display,
    sayings: &[
        Saying { said: spoken(&["Ekranı siyah beyaz yap", "Siyah beyaz modu aç", "Siyah beyaz moda geç", "Siyah beyaz moda geçir", "Siyah beyaz moda al", "Ekranı gri yap", "Ekranı renksiz yap", "Gri tonlamayı aç", "Gri moda geç", "Renkleri kapat"], &["make screen black and white", "turn on grayscale", "turn grayscale on", "enable grayscale", "grayscale on"]), lines: Lines::Same(&["display gray on"]) },
        Saying { said: spoken(&["Siyah beyaz modu kapat", "Siyah beyaz moddan çık", "Ekranı renkli yap", "Gri tonlamayı kapat", "Gri moddan çık", "Renkleri aç", "Renkleri geri getir"], &["turn off grayscale", "turn grayscale off", "disable grayscale", "grayscale off", "turn colors back on", "bring back colors"]), lines: Lines::Same(&["display gray off"]) },
        Saying { said: spoken(&["Hareketi azalt", "Animasyonları kapat", "Animasyonları azalt"], &["reduce motion", "turn off animations", "disable animations"]), lines: Lines::Same(&["display calm on"]) },
        Saying { said: spoken(&["Animasyonları aç", "Animasyonları geri getir"], &["turn on animations", "enable animations", "turn animations back on"]), lines: Lines::Same(&["display calm off"]) },
        Saying { said: spoken(&["Saydamlığı azalt", "Saydamlığı kapat"], &["reduce transparency", "turn off transparency"]), lines: Lines::Same(&["display solid on"]) },
        Saying { said: spoken(&["Saydamlığı aç", "Saydamlığı geri getir"], &["turn on transparency", "turn transparency back on"]), lines: Lines::Same(&["display solid off"]) },
        Saying { said: spoken(&["Kontrastı artır", "Kontrastı yükselt"], &["increase contrast", "raise contrast"]), lines: Lines::Same(&["display contrast on"]) },
        Saying { said: spoken(&["Kontrastı azalt", "Kontrastı düşür", "Kontrastı normale döndür"], &["reduce contrast", "decrease contrast", "lower contrast"]), lines: Lines::Same(&["display contrast off"]) },
    ],
    fillers: PHONE,
};

fn display(rest: &str) -> Option<Deed> {
    let (word, state) = rest.split_once(' ')?;
    let (_, look, doing, there, gone) = LOOKS.into_iter().find(|(name, ..)| *name == word)?;
    match state.trim() {
        "on" => Some(tell(Command::Look(look, true), doing, there)),
        "off" => Some(tell(Command::Look(look, false), doing, gone)),
        _ => None,
    }
}
