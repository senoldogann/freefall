//! What iOS lays over whatever is open: Control Center, the notifications and the app switcher.

use super::{Ability, Deed, Saying, tell};
use crate::core::command::{Command, Place};

pub const SHOW: Ability = Ability {
    verb: "show",
    manual: &[
        ("show controls", "open Control Center, for what no line here does: flashlight, hotspot, screen recording, silent mode. Go on as on any page, and end with home"),
        ("show notifications", "open the list of notifications; look after it to read them. Also: show apps for the app switcher"),
    ],
    read,
    sayings: &[
        Saying { said: &["Denetim Merkezi'ni aç", "Denetim Merkezi'ni göster", "Kontrol merkezini aç", "Kontrol merkezini göster"], lines: &["show controls", "done \"Denetim Merkezi açık.\""] },
        Saying { said: &["Bildirimleri aç", "Bildirimleri göster", "Bildirimlerimi aç", "Bildirimlerimi göster", "Bildirim Merkezi'ni aç", "Bildirim Merkezi'ni göster"], lines: &["show notifications", "done \"Bildirimlerin açık.\""] },
        Saying { said: &["Açık uygulamaları göster", "Uygulama değiştiriciyi aç", "Uygulama geçişini aç"], lines: &["show apps", "done \"Açık uygulamaların burada.\""] },
    ],
    fillers: &["telefondaki", "tum", "butun"],
};

fn read(rest: &str) -> Option<Deed> {
    Some(match rest {
        "controls" => tell(Command::Show(Place::Controls), "Denetim Merkezi açılıyor", ""),
        "notifications" => tell(Command::Show(Place::Notifications), "Bildirimler açılıyor", ""),
        "apps" => tell(Command::Show(Place::Apps), "Açık uygulamalara bakılıyor", ""),
        _ => return None,
    })
}
