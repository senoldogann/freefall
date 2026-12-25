//! Whatever plays music or a video, in any app.

use super::{Ability, Deed, Saying, tell};
use crate::core::command::{Button, Command};

pub const MEDIA: Ability = Ability {
    verb: "media",
    manual: &[("media pause", "stop what plays, in whichever app; also: media play to go on, media next, media previous")],
    read,
    sayings: &[
        Saying { said: &["Müziği durdur", "Müziği duraklat", "Müziği kapat", "Müziği kes", "Müziği sustur", "Şarkıyı durdur", "Şarkıyı duraklat", "Şarkıyı kapat", "Videoyu durdur", "Videoyu duraklat", "Müzik dursun"], lines: &["media pause"] },
        Saying { said: &["Müziği devam ettir", "Müziğe devam et", "Şarkıyı devam ettir", "Şarkıya devam et", "Videoyu devam ettir", "Müzik devam etsin", "Kaldığı yerden çal"], lines: &["media play"] },
        Saying { said: &["Sonraki şarkı", "Sonraki şarkıya geç", "Sonraki şarkıyı aç", "Sonraki şarkıyı çal", "Sıradaki şarkıya geç", "Şarkıyı geç", "Şarkıyı atla", "Şarkıyı değiştir", "Sonraki parçaya geç"], lines: &["media next"] },
        Saying { said: &["Önceki şarkı", "Önceki şarkıya geç", "Önceki şarkıya dön", "Önceki şarkıyı aç", "Önceki şarkıyı çal", "Önceki parçaya dön"], lines: &["media previous"] },
    ],
    fillers: &["calan", "bir", "bu"],
};

fn read(rest: &str) -> Option<Deed> {
    let press = |button: Button, doing: &str, done: &str| tell(Command::Press(vec![(button, 1)]), doing, done);
    Some(match rest {
        "pause" => press(Button::Pause, "Durduruluyor", "Durdurdum."),
        "play" => press(Button::Play, "Devam ettiriliyor", "Devam ediyor."),
        "next" => press(Button::Next, "Sonrakine geçiliyor", "Sonrakine geçtim."),
        "previous" => press(Button::Previous, "Öncekine dönülüyor", "Öncekine döndüm."),
        _ => return None,
    })
}
