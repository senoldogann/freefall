//! Whatever plays music or a video, in any app.

use super::{Ability, Deed, Lines, Saying, spoken, tell};
use crate::core::command::{Button, Command};
use crate::language::{Both, both};

pub const MEDIA: Ability = Ability {
    verb: "media",
    manual: &[("media pause", "stop what plays, in whichever app; also: media play to go on, media next, media previous")],
    read,
    sayings: &[
        Saying { said: spoken(&["Müziği durdur", "Müziği duraklat", "Müziği kapat", "Müziği kes", "Müziği sustur", "Şarkıyı durdur", "Şarkıyı duraklat", "Şarkıyı kapat", "Videoyu durdur", "Videoyu duraklat", "Müzik dursun"], &["pause music", "stop music", "pause song", "stop song", "pause video", "stop video"]), lines: Lines::Same(&["media pause"]) },
        Saying { said: spoken(&["Müziği devam ettir", "Müziğe devam et", "Şarkıyı devam ettir", "Şarkıya devam et", "Videoyu devam ettir", "Müzik devam etsin", "Kaldığı yerden çal"], &["resume music", "continue music", "resume song", "resume video"]), lines: Lines::Same(&["media play"]) },
        Saying { said: spoken(&["Sonraki şarkı", "Sonraki şarkıya geç", "Sonraki şarkıyı aç", "Sonraki şarkıyı çal", "Sıradaki şarkıya geç", "Şarkıyı geç", "Şarkıyı atla", "Şarkıyı değiştir", "Sonraki parçaya geç"], &["next song", "skip song", "play next song", "next track"]), lines: Lines::Same(&["media next"]) },
        Saying { said: spoken(&["Önceki şarkı", "Önceki şarkıya geç", "Önceki şarkıya dön", "Önceki şarkıyı aç", "Önceki şarkıyı çal", "Önceki parçaya dön"], &["previous song", "play previous song", "previous track", "go back to previous song"]), lines: Lines::Same(&["media previous"]) },
    ],
    fillers: spoken(&["calan", "bir", "bu"], &["the", "this", "my"]),
};

fn read(rest: &str) -> Option<Deed> {
    let press = |button: Button, doing: Both, done: Both| tell(Command::Press(vec![(button, 1)]), doing, done);
    Some(match rest {
        "pause" => press(Button::Pause, both("Durduruluyor", "Pausing"), both("Durdurdum.", "Paused.")),
        "play" => press(Button::Play, both("Devam ettiriliyor", "Playing"), both("Devam ediyor.", "It is playing again.")),
        "next" => press(Button::Next, both("Sonrakine geçiliyor", "Going to the next one"), both("Sonrakine geçtim.", "This is the next one.")),
        "previous" => press(Button::Previous, both("Öncekine dönülüyor", "Going to the previous one"), both("Öncekine döndüm.", "This is the previous one.")),
        _ => return None,
    })
}
