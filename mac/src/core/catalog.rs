//! Which apps there are and what people call them.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{links, words};
use crate::language::{Both, both};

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
const APPLE: [(&str, Both); 47] = [
    ("com.apple.AppStore", both("App Store", "App Store")),
    ("com.apple.Bridge", both("Watch", "Watch")),
    ("com.apple.DocumentsApp", both("Dosyalar", "Files")),
    ("com.apple.Fitness", both("Fitness", "Fitness")),
    ("com.apple.Health", both("Sağlık", "Health")),
    ("com.apple.Home", both("Ev", "Home")),
    ("com.apple.Keynote", both("Keynote", "Keynote")),
    ("com.apple.Magnifier", both("Büyüteç", "Magnifier")),
    ("com.apple.Maps", both("Harita", "Maps")),
    ("com.apple.MobileAddressBook", both("Kişiler", "Contacts")),
    ("com.apple.MobileSMS", both("Mesajlar", "Messages")),
    ("com.apple.MobileStore", both("iTunes Store", "iTunes Store")),
    ("com.apple.Music", both("Müzik", "Music")),
    ("com.apple.Numbers", both("Numbers", "Numbers")),
    ("com.apple.Pages", both("Pages", "Pages")),
    ("com.apple.Passbook", both("Cüzdan", "Wallet")),
    ("com.apple.Passwords", both("Parolalar", "Passwords")),
    ("com.apple.Preferences", both("Ayarlar", "Settings")),
    ("com.apple.Preview", both("Önizleme", "Preview")),
    ("com.apple.TestFlight", both("TestFlight", "TestFlight")),
    ("com.apple.Translate", both("Çeviri", "Translate")),
    ("com.apple.VoiceMemos", both("Ses Kayıtları", "Voice Memos")),
    ("com.apple.calculator", both("Hesap Makinesi", "Calculator")),
    ("com.apple.camera", both("Kamera", "Camera")),
    ("com.apple.compass", both("Pusula", "Compass")),
    ("com.apple.facetime", both("FaceTime", "FaceTime")),
    ("com.apple.findmy", both("Bul", "Find My")),
    ("com.apple.freeform", both("Freeform", "Freeform")),
    ("com.apple.games", both("Oyunlar", "Games")),
    ("com.apple.iBooks", both("Kitaplar", "Books")),
    ("com.apple.iMovie", both("iMovie", "iMovie")),
    ("com.apple.journal", both("Günlük", "Journal")),
    ("com.apple.measure", both("Ölçüm", "Measure")),
    ("com.apple.mobilecal", both("Takvim", "Calendar")),
    ("com.apple.mobilegarageband", both("GarageBand", "GarageBand")),
    ("com.apple.mobilemail", both("Mail", "Mail")),
    ("com.apple.mobilenotes", both("Notlar", "Notes")),
    ("com.apple.mobilephone", both("Telefon", "Phone")),
    ("com.apple.mobilesafari", both("Safari", "Safari")),
    ("com.apple.mobileslideshow", both("Fotoğraflar", "Photos")),
    ("com.apple.mobiletimer", both("Saat", "Clock")),
    ("com.apple.podcasts", both("Podcast'ler", "Podcasts")),
    ("com.apple.reminders", both("Anımsatıcılar", "Reminders")),
    ("com.apple.shortcuts", both("Kestirmeler", "Shortcuts")),
    ("com.apple.stocks", both("Borsa", "Stocks")),
    ("com.apple.tips", both("İpuçları", "Tips")),
    ("com.apple.weather", both("Hava Durumu", "Weather")),
];

const EVERYDAY: [&str; 14] =
    ["saat", "clock", "telefon", "phone", "muzik", "music", "harita", "maps", "notes", "home", "files", "watch", "tips", "games"];

/// An app with its names folded once, because they are compared with whatever is looked for.
#[derive(Debug)]
struct Entry {
    app: App,
    /// What the owner calls it, for Apple's apps.
    own: Option<&'static str>,
    folded_name: String,
    folded_own: Option<String>,
}

impl Entry {
    fn folded(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.folded_name.as_str()).chain(self.folded_own.as_deref())
    }

    fn is_called(&self, wanted: &str) -> bool {
        self.folded().any(|name| name == wanted)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Catalog {
    /// Never changed once built, so that its clones share it.
    apps: Arc<[Entry]>,
}

impl Catalog {
    pub fn new(installed: Vec<App>) -> Self {
        let known = |app: &App| APPLE.iter().find(|(bundle_id, _)| *bundle_id == app.bundle_id).map(|(_, name)| name.now());
        let apps = installed.into_iter().map(|app| (known(&app), app)).filter(|(own, app)| own.is_some() || !app.bundle_id.starts_with("com.apple."));
        Self { apps: apps.map(|(own, app)| Entry { folded_name: fold(&app.name), folded_own: own.map(fold), app, own }).collect() }
    }

    /// One name for each app, for the model.
    pub fn names(&self) -> Vec<String> {
        self.apps.iter().map(|Entry { app, own, .. }| own.map_or_else(|| app.name.clone(), str::to_owned)).collect()
    }

    /// The names of the apps that do not come from Apple.
    pub fn others(&self) -> Vec<String> {
        self.apps.iter().filter(|entry| entry.own.is_none()).map(|entry| entry.app.name.clone()).collect()
    }

    /// What the owner calls the app with this id.
    pub fn name(&self, bundle_id: &str) -> Option<&str> {
        self.apps.iter().find(|entry| entry.app.bundle_id == bundle_id).map(|Entry { app, own, .. }| own.unwrap_or(&app.name))
    }

    /// Every app with this whole name, whether by its display name or the name the owner uses.
    pub(crate) fn exactly_called(&self, name: &str) -> impl Iterator<Item = &App> {
        let wanted = fold(name);
        self.apps.iter().filter(move |entry| entry.is_called(&wanted)).map(|entry| &entry.app)
    }

    /// Links the model can use, one line for each app.
    pub fn links(&self) -> Vec<String> {
        links::known(self.apps.iter().map(|Entry { app, own, .. }| (own.unwrap_or(&app.name), app)))
    }

    /// The app somebody is talking about: "WhatsApp'tan Ahmet'e...". Names that are also everyday words count only with
    /// an ending that hangs on names, as in "Haritalar'da". One that something is done in or with comes before what is
    /// looked for there: "App Store'da Netflix sayfasını aç". Else of several the last is meant: "Ayarlar değil Takvim".
    pub fn mentioned(&self, text: &str) -> Option<&App> {
        let names: Vec<String> = text.split_whitespace().filter_map(|word| word.split_once(['\'', '’'])).map(|(name, _)| fold(name).trim().to_owned()).collect();
        let text = fold(text);
        // both are given a name that is folded already
        let place = |name: &str| {
            let word = name.trim();
            if EVERYDAY.contains(&word) {
                let is_name = |said: &String| *said == word || *said == format!("{word}lar") || *said == format!("{word}ler");
                return names.iter().any(is_name).then(|| text.rfind(&format!(" {word}"))).flatten();
            }
            // Turkish hangs endings on names, sometimes without an apostrophe
            if word.len() < 4 { None } else { text.rfind(name).or_else(|| if word.len() >= 6 { text.rfind(&format!(" {word}")) } else { None }) }
        };
        // "in" or "from" hangs on the name, with or without the apostrophe. "Safari'den Notlar'a geç" is about leaving it
        let is_where = |at: usize, name: &str| {
            let rest = text[at + name.trim_end().len()..].trim_start();
            let rest = rest.strip_prefix("lar").or_else(|| rest.strip_prefix("ler")).unwrap_or(rest).trim_start();
            let has = |endings: &[&str]| endings.iter().any(|ending| rest.strip_prefix(ending).is_some_and(|after| after.starts_with(' ')));
            has(&["de", "da", "te", "ta", "deki", "daki", "teki", "taki"]) || (has(&["den", "dan", "ten", "tan"]) && ![" cik", " gec "].iter().any(|word| rest.contains(word)))
        };
        let found = |name: &str| place(name).map(|at| (is_where(at, name), at));
        let places = self.apps.iter().filter_map(|entry| found(&entry.folded_name).max(entry.folded_own.as_deref().and_then(found)).map(|at| (at, &entry.app)));
        places.max_by_key(|(at, _)| *at).map(|(_, app)| app)
    }

    /// The app to open when nothing but its name was said, and only by its whole name. "Müzik aç" asks for music, not for
    /// an app.
    pub fn to_open(&self, name: &str) -> Option<&App> {
        let wanted = fold(name);
        if EVERYDAY.contains(&wanted.trim()) { None } else { self.apps.iter().find(|entry| entry.is_called(&wanted)).map(|entry| &entry.app) }
    }

    pub fn find(&self, name: &str) -> Option<&App> {
        let wanted = fold(name);
        if let Some(entry) = self.apps.iter().find(|entry| entry.is_called(&wanted)) {
            return Some(&entry.app);
        }
        // "Instagram" for "Instagram Lite", but only when there is one such app
        let mut fitting = self.apps.iter().filter(|entry| entry.folded().any(|name| name.starts_with(&wanted) || wanted.starts_with(name)));
        match (fitting.next(), fitting.next()) {
            (Some(only), None) => Some(&only.app),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::language::Language;

    /// The lookups as they were when every name was folded at every question, word for word. What is answered now is held against them.
    struct Before(Vec<(App, Option<&'static str>)>);

    impl Before {
        fn new(installed: Vec<App>) -> Self {
            let known = |app: &App| APPLE.iter().find(|(bundle_id, _)| *bundle_id == app.bundle_id).map(|(_, name)| name.now());
            let apps = installed.into_iter().map(|app| (known(&app), app));
            Self(apps.filter(|(name, app)| name.is_some() || !app.bundle_id.starts_with("com.apple.")).map(|(name, app)| (app, name)).collect())
        }

        fn exactly_called(&self, name: &str) -> impl Iterator<Item = &App> {
            let wanted = fold(name);
            self.0.iter().filter(move |(app, own)| fold(&app.name) == wanted || own.is_some_and(|own| fold(own) == wanted)).map(|(app, _)| app)
        }

        fn mentioned(&self, text: &str) -> Option<&App> {
            let names: Vec<String> = text.split_whitespace().filter_map(|word| word.split_once(['\'', '’'])).map(|(name, _)| fold(name).trim().to_owned()).collect();
            let text = fold(text);
            let place = |name: &str| {
                let name = fold(name);
                let word = name.trim();
                if EVERYDAY.contains(&word) {
                    let is_name = |said: &String| *said == word || *said == format!("{word}lar") || *said == format!("{word}ler");
                    return names.iter().any(is_name).then(|| text.rfind(&format!(" {word}"))).flatten();
                }
                if word.len() < 4 { None } else { text.rfind(&name).or_else(|| if word.len() >= 6 { text.rfind(&format!(" {word}")) } else { None }) }
            };
            let is_where = |at: usize, name: &str| {
                let rest = text[at + fold(name).trim_end().len()..].trim_start();
                let rest = rest.strip_prefix("lar").or_else(|| rest.strip_prefix("ler")).unwrap_or(rest).trim_start();
                let has = |endings: &[&str]| endings.iter().any(|ending| rest.strip_prefix(ending).is_some_and(|after| after.starts_with(' ')));
                has(&["de", "da", "te", "ta", "deki", "daki", "teki", "taki"]) || (has(&["den", "dan", "ten", "tan"]) && ![" cik", " gec "].iter().any(|word| rest.contains(word)))
            };
            let found = |name: &str| place(name).map(|at| (is_where(at, name), at));
            let places = self.0.iter().filter_map(|(app, own)| found(&app.name).max(own.and_then(found)).map(|at| (at, app)));
            places.max_by_key(|(at, _)| *at).map(|(_, app)| app)
        }

        fn to_open(&self, name: &str) -> Option<&App> {
            let wanted = fold(name);
            let is_it = |(app, own): &&(App, Option<&'static str>)| fold(&app.name) == wanted || own.is_some_and(|own| fold(own) == wanted);
            if EVERYDAY.contains(&wanted.trim()) { None } else { self.0.iter().find(is_it).map(|(app, _)| app) }
        }

        fn find(&self, name: &str) -> Option<&App> {
            let wanted = fold(name);
            let names = |(app, own): &(App, Option<&'static str>)| [Some(fold(&app.name)), own.map(fold)];
            let fits = |test: &dyn Fn(&str) -> bool| {
                self.0.iter().filter(|entry| names(entry).into_iter().flatten().any(|name| test(&name))).map(|(app, _)| app).collect::<Vec<_>>()
            };
            if let Some(app) = fits(&|name| name == wanted).first() {
                return Some(app);
            }
            match fits(&|name| name.starts_with(&wanted) || wanted.starts_with(name))[..] {
                [only] => Some(only),
                _ => None,
            }
        }
    }

    /// Made-up names of every kind that is compared in a special way.
    const NAMES: [&str; 60] = [
        "WhatsApp", "WhatsApp Business", "Instagram", "Instagram Lite", "Threads", "İşCep", "Işık Kırtasiye", "IŞIK", "ışık", "IKEA", "İKEA", "Ikea Place", "İETT", "Iett Mobil", "Yapı Kredi", "YapıKredi",
        "Ziraat Mobil", "Ziraat Mobil", "Getir", "getir yemek", "Trendyol", "Trendyol Go", "e-Devlet", "sahibinden.com", "X", "OP", "A101", "N11", "MİGROS", "Migros Hemen", "Domino’s", "McDonald's", "Çağrı Merkezi",
        "Öğün", "Şok", "Âlâ Kâğıt", "Google Maps", "Maps", "Harita", "Haritalar Pro", "Saat", "Clock Pro", "Telefon", "Müzik", "YouTube", "YouTube Music", "Uber", "Uber Eats", "Spotify", "Netflix", "sendButton",
        "Notes Plus", "Ayarlar Yardımcısı", "  Padded  ", "Straße", "ǅemo", "Files", "Watch", "", "!!!",
    ];

    /// The same numbers in every run.
    struct Dice(u64);

    impl Dice {
        fn under(&mut self, limit: usize) -> usize {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (self.0 >> 33) as usize % limit
        }
    }

    /// So many apps in an order of chance: some of Apple's, among them parts of iOS, and others, some with a name twice.
    fn phone(size: usize, dice: &mut Dice) -> Vec<App> {
        let app = |bundle_id: String, name: String| App { bundle_id, name, schemes: Vec::new() };
        (0..size).map(|at| match dice.under(8) {
            0 | 1 => {
                let (bundle_id, name) = APPLE[dice.under(APPLE.len())];
                app(bundle_id.into(), name.english.into())
            }
            2 => app(format!("com.apple.part{at}"), NAMES[dice.under(NAMES.len())].into()),
            3 | 4 if size > 10 => app(format!("fi.app{at}"), format!("{} {}", NAMES[dice.under(NAMES.len())], NAMES[dice.under(NAMES.len())])),
            _ => app(format!("fi.app{at}"), NAMES[dice.under(NAMES.len())].into()),
        }).collect()
    }

    /// What may be asked for, said about this app, which may have a second name, and another one.
    fn questions(name: &str, twin: &str, other: &str, dice: &mut Dice) -> Vec<String> {
        let cut = |dice: &mut Dice| name.chars().take(dice.under(name.chars().count() + 1)).collect::<String>();
        let first = name.split_whitespace().next().unwrap_or_default();
        vec![
            name.into(), name.to_lowercase(), name.to_uppercase(), name.replace('i', "İ").replace('I', "ı"), name.replace('ı', "I").replace('İ', "i"),
            cut(dice), cut(dice), first.into(), format!("{name} lite"), format!("{name}x"), format!(" {name}! "), format!("{name}'ı aç"), format!("{name}’da {other} sayfasını aç"),
            format!("{name}lar'da {other}'ı ara"), format!("{name} değil {other}"), format!("{name}den {other}a geç "), format!("{name}'dan çık {other}'ı aç"), format!("{other}da {name} bul"),
            format!("{name} {other} {twin}"), format!("{twin} değil {other} {name}'a geç "),
        ]
    }

    /// Where in its list an app that was answered stands: two apps may have the same name.
    fn at<'a>(apps: impl Iterator<Item = &'a App>, found: &App) -> Option<usize> {
        apps.into_iter().position(|app| std::ptr::eq(app, found))
    }

    #[test]
    fn folding_the_names_once_changes_no_answer() {
        let mut dice = Dice(7);
        let (mut asked, mut answered) = (0, [0; 4]);
        for language in [Language::Turkish, Language::English] {
            for size in [0, 1, 2, 3, 5, 12, 50, 50, 200, 500] {
                for _ in 0..if size < 10 { 12 } else { 1 } {
                    let installed = phone(size, &mut dice);
                    let (catalog, before) = language.within(|| (Catalog::new(installed.clone()), Before::new(installed)));
                    let now = |found: &App| at(catalog.apps.iter().map(|entry| &entry.app), found);
                    let then = |found: &App| at(before.0.iter().map(|(app, _)| app), found);
                    assert_eq!(catalog.apps.len(), before.0.len());
                    let mut about: Vec<String> = ["", " ", "!", "Nope Nothing", "saat kaç", "Haritalar'da ara", "müzik", "Müziği aç", "phone'u aç", "maps"].map(str::to_owned).to_vec();
                    for _ in 0..12 {
                        let entry = (!catalog.apps.is_empty()).then(|| &catalog.apps[dice.under(catalog.apps.len())]);
                        let (name, twin) = match entry {
                            Some(Entry { app, own: Some(own), .. }) if dice.under(2) == 0 => (*own, app.name.as_str()),
                            Some(Entry { app, own, .. }) if dice.under(5) != 0 => (app.name.as_str(), own.unwrap_or(&app.name)),
                            _ => (NAMES[dice.under(NAMES.len())], NAMES[dice.under(NAMES.len())]),
                        };
                        about.extend(questions(name, twin, NAMES[dice.under(NAMES.len())], &mut dice));
                    }
                    for question in &about {
                        let found = [catalog.find(question).map(now), catalog.to_open(question).map(now), catalog.mentioned(question).map(now)];
                        assert_eq!(found, [before.find(question).map(then), before.to_open(question).map(then), before.mentioned(question).map(then)], "{question:?} among {size}");
                        let called: Vec<_> = catalog.exactly_called(question).map(now).collect();
                        assert_eq!(called, before.exactly_called(question).map(then).collect::<Vec<_>>(), "{question:?} among {size}");
                        asked += 1;
                        answered.iter_mut().zip(found.iter().map(Option::is_some).chain([called.len() > 1])).for_each(|(count, is_so)| *count += usize::from(is_so));
                    }
                }
            }
        }
        // the questions are of use only if each kind of lookup often answers and often does not
        assert!(asked > 2000 && answered.iter().all(|count| *count > 200 && *count < asked), "{asked} {answered:?}");
    }

    #[test]
    fn clones_share_the_apps() {
        let catalog = Catalog::new(phone(50, &mut Dice(1)));
        assert!(Arc::ptr_eq(&catalog.apps, &catalog.clone().apps));
    }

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
