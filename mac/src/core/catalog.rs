//! Which apps there are and what people call them.

use serde::{Deserialize, Serialize};

use super::{links, words};

/// App names are written with capitals inside, such as WhatsApp, but are one word.
fn fold(name: &str) -> String {
    words::fold(&name.to_lowercase())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    pub bundle_id: String,
    pub name: String,
    /// How the links begin that are this app's own, such as "whatsapp".
    pub schemes: Vec<String>,
}

/// Apple's apps are listed by their English names, whatever language the phone speaks. Those that are not here are
/// parts of iOS that nobody opens.
const APPLE: [(&str, &str); 47] = [
    ("com.apple.AppStore", "App Store"),
    ("com.apple.Bridge", "Watch"),
    ("com.apple.DocumentsApp", "Dosyalar"),
    ("com.apple.Fitness", "Fitness"),
    ("com.apple.Health", "Sağlık"),
    ("com.apple.Home", "Ev"),
    ("com.apple.Keynote", "Keynote"),
    ("com.apple.Magnifier", "Büyüteç"),
    ("com.apple.Maps", "Harita"),
    ("com.apple.MobileAddressBook", "Kişiler"),
    ("com.apple.MobileSMS", "Mesajlar"),
    ("com.apple.MobileStore", "iTunes Store"),
    ("com.apple.Music", "Müzik"),
    ("com.apple.Numbers", "Numbers"),
    ("com.apple.Pages", "Pages"),
    ("com.apple.Passbook", "Cüzdan"),
    ("com.apple.Passwords", "Parolalar"),
    ("com.apple.Preferences", "Ayarlar"),
    ("com.apple.Preview", "Önizleme"),
    ("com.apple.TestFlight", "TestFlight"),
    ("com.apple.Translate", "Çeviri"),
    ("com.apple.VoiceMemos", "Ses Kayıtları"),
    ("com.apple.calculator", "Hesap Makinesi"),
    ("com.apple.camera", "Kamera"),
    ("com.apple.compass", "Pusula"),
    ("com.apple.facetime", "FaceTime"),
    ("com.apple.findmy", "Bul"),
    ("com.apple.freeform", "Freeform"),
    ("com.apple.games", "Oyunlar"),
    ("com.apple.iBooks", "Kitaplar"),
    ("com.apple.iMovie", "iMovie"),
    ("com.apple.journal", "Günlük"),
    ("com.apple.measure", "Ölçüm"),
    ("com.apple.mobilecal", "Takvim"),
    ("com.apple.mobilegarageband", "GarageBand"),
    ("com.apple.mobilemail", "Mail"),
    ("com.apple.mobilenotes", "Notlar"),
    ("com.apple.mobilephone", "Telefon"),
    ("com.apple.mobilesafari", "Safari"),
    ("com.apple.mobileslideshow", "Fotoğraflar"),
    ("com.apple.mobiletimer", "Saat"),
    ("com.apple.podcasts", "Podcast'ler"),
    ("com.apple.reminders", "Anımsatıcılar"),
    ("com.apple.shortcuts", "Kestirmeler"),
    ("com.apple.stocks", "Borsa"),
    ("com.apple.tips", "İpuçları"),
    ("com.apple.weather", "Hava Durumu"),
];

const EVERYDAY: [&str; 14] =
    ["saat", "clock", "telefon", "phone", "muzik", "music", "harita", "maps", "notes", "home", "files", "watch", "tips", "games"];

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    apps: Vec<(App, Option<&'static str>)>,
}

impl Catalog {
    pub fn new(installed: Vec<App>) -> Self {
        let known = |app: &App| APPLE.iter().find(|(bundle_id, _)| *bundle_id == app.bundle_id).map(|(_, name)| *name);
        let apps = installed.into_iter().map(|app| (known(&app), app));
        Self { apps: apps.filter(|(name, app)| name.is_some() || !app.bundle_id.starts_with("com.apple.")).map(|(name, app)| (app, name)).collect() }
    }

    /// One name for each app, for the model.
    pub fn names(&self) -> Vec<String> {
        self.apps.iter().map(|(app, own)| own.map_or_else(|| app.name.clone(), str::to_owned)).collect()
    }

    /// The names of the apps that do not come from Apple.
    pub fn others(&self) -> Vec<String> {
        self.apps.iter().filter(|(_, own)| own.is_none()).map(|(app, _)| app.name.clone()).collect()
    }

    /// What the owner calls the app with this id.
    pub fn name(&self, bundle_id: &str) -> Option<&str> {
        self.apps.iter().find(|(app, _)| app.bundle_id == bundle_id).map(|(app, own)| own.unwrap_or(&app.name))
    }

    /// Every app with this whole name, whether by its display name or the name the owner uses.
    pub(crate) fn exactly_called(&self, name: &str) -> impl Iterator<Item = &App> {
        let wanted = fold(name);
        self.apps.iter().filter(move |(app, own)| fold(&app.name) == wanted || own.is_some_and(|own| fold(own) == wanted)).map(|(app, _)| app)
    }

    /// Links the model can use, one line for each app.
    pub fn links(&self) -> Vec<String> {
        links::known(self.apps.iter().map(|(app, own)| (own.unwrap_or(&app.name), app)))
    }

    /// The app somebody is talking about: "WhatsApp'tan Ahmet'e...". Names that are also everyday words count only with
    /// an ending that hangs on names, as in "Haritalar'da". One that something is done in or with comes before what is
    /// looked for there: "App Store'da Netflix sayfasını aç". Else of several the last is meant: "Ayarlar değil Takvim".
    pub fn mentioned(&self, text: &str) -> Option<&App> {
        let names: Vec<String> = text.split_whitespace().filter_map(|word| word.split_once(['\'', '’'])).map(|(name, _)| fold(name).trim().to_owned()).collect();
        let text = fold(text);
        let place = |name: &str| {
            let name = fold(name);
            let word = name.trim();
            if EVERYDAY.contains(&word) {
                let is_name = |said: &String| *said == word || *said == format!("{word}lar") || *said == format!("{word}ler");
                return names.iter().any(is_name).then(|| text.rfind(&format!(" {word}"))).flatten();
            }
            // Turkish hangs endings on names, sometimes without an apostrophe
            if word.len() < 4 { None } else { text.rfind(&name).or_else(|| if word.len() >= 6 { text.rfind(&format!(" {word}")) } else { None }) }
        };
        // "in" or "from" hangs on the name, with or without the apostrophe. "Safari'den Notlar'a geç" is about leaving it
        let is_where = |at: usize, name: &str| {
            let rest = text[at + fold(name).trim_end().len()..].trim_start();
            let rest = rest.strip_prefix("lar").or_else(|| rest.strip_prefix("ler")).unwrap_or(rest).trim_start();
            let has = |endings: &[&str]| endings.iter().any(|ending| rest.strip_prefix(ending).is_some_and(|after| after.starts_with(' ')));
            has(&["de", "da", "te", "ta", "deki", "daki", "teki", "taki"]) || (has(&["den", "dan", "ten", "tan"]) && ![" cik", " gec "].iter().any(|word| rest.contains(word)))
        };
        let found = |name: &str| place(name).map(|at| (is_where(at, name), at));
        let places = self.apps.iter().filter_map(|(app, own)| found(&app.name).max(own.and_then(found)).map(|at| (at, app)));
        places.max_by_key(|(at, _)| *at).map(|(_, app)| app)
    }

    /// The app to open when nothing but its name was said, and only by its whole name. "Müzik aç" asks for music, not for
    /// an app.
    pub fn to_open(&self, name: &str) -> Option<&App> {
        let wanted = fold(name);
        let is_it = |(app, own): &&(App, Option<&'static str>)| fold(&app.name) == wanted || own.is_some_and(|own| fold(own) == wanted);
        if EVERYDAY.contains(&wanted.trim()) { None } else { self.apps.iter().find(is_it).map(|(app, _)| app) }
    }

    pub fn find(&self, name: &str) -> Option<&App> {
        let wanted = fold(name);
        let names = |(app, own): &(App, Option<&'static str>)| [Some(fold(&app.name)), own.map(fold)];
        let fits = |test: &dyn Fn(&str) -> bool| {
            self.apps.iter().filter(|entry| names(entry).into_iter().flatten().any(|name| test(&name))).map(|(app, _)| app).collect::<Vec<_>>()
        };
        if let Some(app) = fits(&|name| name == wanted).first() {
            return Some(app);
        }
        // "Instagram" for "Instagram Lite", but only when there is one such app
        match fits(&|name| name.starts_with(&wanted) || wanted.starts_with(name))[..] {
            [only] => Some(only),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_are_found_by_either_name() {
        let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
        let catalog = Catalog::new(vec![app("com.apple.Preferences", "Settings"), app("net.whatsapp.WhatsApp", "WhatsApp"), app("com.apple.HangHUD", "HangHUD")]);
        assert_eq!(catalog.names(), ["Ayarlar", "WhatsApp"]);
        for name in ["ayarlar", "Settings"] {
            assert_eq!(catalog.find(name).map(|app| app.bundle_id.as_str()), Some("com.apple.Preferences"));
        }
        assert_eq!(catalog.find("whatsapp").map(|app| app.name.as_str()), Some("WhatsApp"));
        assert_eq!(catalog.find("HangHUD"), None);
        let mentioned = |text: &str| catalog.mentioned(text).map(|app| app.name.as_str());
        assert_eq!(mentioned("whatsapptan Ahmet'e geliyorum yaz"), Some("WhatsApp"));
        assert_eq!(mentioned("Ayarlar'da karanlık modu"), Some("Settings"));
        assert_eq!(mentioned("saat kaç"), None);
        assert_eq!(mentioned("Ayarlar değil WhatsApp'ı aç"), Some("WhatsApp"));
        assert_eq!(mentioned("WhatsApp değil Ayarlar'ı aç"), Some("Settings"));
        assert_eq!(mentioned("Ayarlar'da WhatsApp sayfasını aç"), Some("Settings"));
        assert_eq!(mentioned("Ayarlarda WhatsApp'ı bul"), Some("Settings"));
        assert_eq!(mentioned("Ayarlar'daki WhatsApp sayfasını aç"), Some("Settings"));
        assert_eq!(mentioned("Ayarlar'dan çık WhatsApp'ı aç"), Some("WhatsApp"));
        assert_eq!(mentioned("Ayarlar'dan WhatsApp'a geç "), Some("WhatsApp"));

        let maps = Catalog::new(vec![app("com.apple.Maps", "Maps"), app("net.whatsapp.WhatsApp", "WhatsApp")]);
        assert_eq!(maps.mentioned("Haritalar'da WhatsApp'ı ara").map(|app| app.name.as_str()), Some("Maps"));
    }
}
