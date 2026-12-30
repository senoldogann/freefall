//! What iOS shows in the place of whatever is open or lays over it: the home screen, Control Center, the notifications and the app
//! switcher.

use super::{Ability, Deed, Lines, Saying, spoken, tell};
use crate::core::command::{Command, Place};
use crate::language::both;

pub const SHOW: Ability = Ability {
    verb: "show",
    manual: &[
        ("show controls", "open Control Center, for what no line here does, such as a focus, screen recording or screen mirroring. Go on as on any page, and end with back"),
        ("show notifications", "open the list of notifications; look after it to read them. Also: show home, and show apps for the app switcher"),
    ],
    read,
    sayings: &[
        Saying { said: spoken(&["Ana ekrana dön", "Ana ekrana git", "Ana ekranı aç", "Ana ekranı göster", "Ana ekranını aç", "Ana ekranını göster", "Ana ekrana geç", "Ana sayfaya dön"], &["go home", "go to home screen", "show home screen", "open home screen", "back to home screen", "go back to home screen"]), lines: Lines::Each(spoken(&["show home", "done \"Ana ekrandasın.\""], &["show home", "done \"You are on your Home Screen.\""])) },
        Saying { said: spoken(&["Denetim Merkezi'ni aç", "Denetim Merkezi'ni göster", "Kontrol merkezini aç", "Kontrol merkezini göster"], &["open control center", "show control center"]), lines: Lines::Each(spoken(&["show controls", "done \"Denetim Merkezi açık.\""], &["show controls", "done \"Control Center is open.\""])) },
        Saying { said: spoken(&["Bildirimleri aç", "Bildirimleri göster", "Bildirimlerimi aç", "Bildirimlerimi göster", "Bildirim Merkezi'ni aç", "Bildirim Merkezi'ni göster"], &["open notifications", "show notifications", "open notification center", "show notification center"]), lines: Lines::Each(spoken(&["show notifications", "done \"Bildirimlerin açık.\""], &["show notifications", "done \"Your notifications are open.\""])) },
        Saying { said: spoken(&["Açık uygulamaları göster", "Uygulama değiştiriciyi aç", "Uygulama geçişini aç"], &["show open apps", "show app switcher", "open app switcher"]), lines: Lines::Each(spoken(&["show apps", "done \"Açık uygulamaların burada.\""], &["show apps", "done \"Here are your open apps.\""])) },
    ],
    fillers: spoken(&["telefondaki", "telefonun", "telefonumun", "tum", "butun"], &["the", "my"]),
};

fn read(rest: &str) -> Option<Deed> {
    Some(match rest {
        "home" => tell(Command::Show(Place::Home), both("Ana ekrana dönülüyor", "Going to the Home Screen"), ""),
        "controls" => tell(Command::Show(Place::Controls), both("Denetim Merkezi açılıyor", "Opening Control Center"), ""),
        "notifications" => tell(Command::Show(Place::Notifications), both("Bildirimler açılıyor", "Opening your notifications"), ""),
        "apps" => tell(Command::Show(Place::Apps), both("Açık uygulamalara bakılıyor", "Looking at your open apps"), ""),
        _ => return None,
    })
}
