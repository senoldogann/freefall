//! How everything on the screen looks. iOS changes it at once and in every app, and no page of the settings opens for it.

use super::{Ability, Deed, Saying, tell};
use crate::core::command::{Command, Look, TextSize};

const PHONE: &[&str] = &["telefonu", "telefonumu", "telefonda", "telefonun", "telefonumun", "telefondaki", "telefonumdaki", "ekrandaki", "tum", "butun", "biraz", "daha", "tekrar", "yeniden"];

pub const DARK: Ability = Ability {
    verb: "dark",
    manual: &[("dark on", "dark appearance everywhere; also: dark off")],
    read: |rest| {
        Some(match rest {
            "on" => tell(Command::Look(Look::Dark, true), "Karanlık görünüme geçiliyor", "Karanlık görünüm açık."),
            "off" => tell(Command::Look(Look::Dark, false), "Aydınlık görünüme geçiliyor", "Karanlık görünüm kapalı."),
            _ => return None,
        })
    },
    sayings: &[
        Saying { said: &["Karanlık modu aç", "Karanlık moda geç", "Karanlık moda al", "Karanlık moda geçir", "Koyu modu aç", "Koyu moda geç", "Koyu temaya geç", "Karanlık temaya geç", "Karanlık görünüme geç"], lines: &["dark on"] },
        Saying { said: &["Karanlık modu kapat", "Karanlık moddan çık", "Koyu modu kapat", "Aydınlık modu aç", "Aydınlık moda geç", "Açık moda geç", "Açık temaya geç", "Aydınlık temaya geç", "Açık görünüme geç"], lines: &["dark off"] },
    ],
    fillers: PHONE,
};

pub const TEXT: Ability = Ability {
    verb: "text",
    manual: &[("text bigger", "the size of the letters in every app; also: text smaller, text usual, text biggest")],
    read: |rest| {
        let (size, doing, done) = match rest {
            "bigger" => (TextSize::Bigger, "Yazılar büyüyor", "Yazılar büyüdü."),
            "smaller" => (TextSize::Smaller, "Yazılar küçülüyor", "Yazılar küçüldü."),
            "usual" => (TextSize::Usual, "Yazılar normal boya dönüyor", "Yazılar normal boyda."),
            "biggest" => (TextSize::Biggest, "Yazılar büyüyor", "Yazılar en büyük boyda."),
            _ => return None,
        };
        Some(tell(Command::Text(size), doing, done))
    },
    sayings: &[
        Saying { said: &["Yazıları büyüt", "Yazıyı büyüt", "Yazı boyutunu büyüt", "Yazı boyutunu artır", "Yazı tipini büyüt", "Yazı tipi boyutunu büyüt", "Yazı tipi boyutunu artır", "Metni büyüt", "Metin boyutunu büyüt", "Harfleri büyüt", "Yazılar çok küçük"], lines: &["text bigger"] },
        Saying { said: &["Yazıları küçült", "Yazıyı küçült", "Yazı boyutunu küçült", "Yazı boyutunu azalt", "Yazı boyutunu düşür", "Yazı tipini küçült", "Yazı tipi boyutunu küçült", "Metni küçült", "Metin boyutunu küçült", "Harfleri küçült", "Yazılar çok büyük"], lines: &["text smaller"] },
        Saying { said: &["Yazıları normal yap", "Yazı boyutunu normal yap", "Yazı boyutunu normale döndür", "Yazıları normale döndür"], lines: &["text usual"] },
        Saying { said: &["Yazıları en büyük yap", "Yazı boyutunu en büyük yap", "Yazıları sonuna kadar büyüt"], lines: &["text biggest"] },
    ],
    fillers: PHONE,
};

/// The word for each in a line, and what the owner reads while it comes, when it is there and when it is gone.
const LOOKS: [(&str, Look, &str, &str, &str); 4] = [
    ("gray", Look::Gray, "Renkler ayarlanıyor", "Ekran siyah beyaz.", "Ekran yine renkli."),
    ("calm", Look::LessMotion, "Hareket ayarlanıyor", "Hareketi azalttım.", "Animasyonlar yine açık."),
    ("solid", Look::LessTransparency, "Saydamlık ayarlanıyor", "Saydamlığı azalttım.", "Saydamlık yine açık."),
    ("contrast", Look::MoreContrast, "Kontrast ayarlanıyor", "Kontrastı artırdım.", "Kontrast yine normal."),
];

pub const DISPLAY: Ability = Ability {
    verb: "display",
    manual: &[("display gray on", "no colours; also: calm for less motion, solid for less transparency, contrast for more of it, and off for each")],
    read: display,
    sayings: &[
        Saying { said: &["Ekranı siyah beyaz yap", "Siyah beyaz modu aç", "Siyah beyaz moda geç", "Siyah beyaz moda geçir", "Siyah beyaz moda al", "Ekranı gri yap", "Ekranı renksiz yap", "Gri tonlamayı aç", "Gri moda geç", "Renkleri kapat"], lines: &["display gray on"] },
        Saying { said: &["Siyah beyaz modu kapat", "Siyah beyaz moddan çık", "Ekranı renkli yap", "Gri tonlamayı kapat", "Gri moddan çık", "Renkleri aç", "Renkleri geri getir"], lines: &["display gray off"] },
        Saying { said: &["Hareketi azalt", "Animasyonları kapat", "Animasyonları azalt"], lines: &["display calm on"] },
        Saying { said: &["Animasyonları aç", "Animasyonları geri getir"], lines: &["display calm off"] },
        Saying { said: &["Saydamlığı azalt", "Saydamlığı kapat"], lines: &["display solid on"] },
        Saying { said: &["Saydamlığı aç", "Saydamlığı geri getir"], lines: &["display solid off"] },
        Saying { said: &["Kontrastı artır", "Kontrastı yükselt"], lines: &["display contrast on"] },
        Saying { said: &["Kontrastı azalt", "Kontrastı düşür", "Kontrastı normale döndür"], lines: &["display contrast off"] },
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
