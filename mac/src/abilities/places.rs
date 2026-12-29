//! What iOS shows in the place of whatever is open or lays over it: the home screen, Control Center, the notifications and the app
//! switcher.

use super::{Ability, Deed, Saying, tell};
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
        Saying { said: &["Ana ekrana dön", "Ana ekrana git", "Ana ekranı aç", "Ana ekranı göster", "Ana ekranını aç", "Ana ekranını göster", "Ana ekrana geç", "Ana sayfaya dön"], lines: &["show home", "done \"Ana ekrandasın.\""] },
        Saying { said: &["Denetim Merkezi'ni aç", "Denetim Merkezi'ni göster", "Kontrol merkezini aç", "Kontrol merkezini göster"], lines: &["show controls", "done \"Denetim Merkezi açık.\""] },
        Saying { said: &["Bildirimleri aç", "Bildirimleri göster", "Bildirimlerimi aç", "Bildirimlerimi göster", "Bildirim Merkezi'ni aç", "Bildirim Merkezi'ni göster"], lines: &["show notifications", "done \"Bildirimlerin açık.\""] },
        Saying { said: &["Açık uygulamaları göster", "Uygulama değiştiriciyi aç", "Uygulama geçişini aç"], lines: &["show apps", "done \"Açık uygulamaların burada.\""] },
    ],
    fillers: &["telefondaki", "telefonun", "telefonumun", "tum", "butun"],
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
