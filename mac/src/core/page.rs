//! The page "Hafıza" in the app: everything that is remembered, said to the owner, each with its reason. And what he can
//! do about it there.

use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use super::atlas::{Atlas, Map};
use super::catalog::Catalog;
use super::fact::{self, Fact, Memory, Source};
use super::habit::Habit;
use super::schedule::{MONTHS, month};
use super::usage::{self, Diary};
use super::precedent;
use super::words::fold;
use crate::language::Language;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// People, groups and places he calls otherwise than the phone does.
    Person,
    App,
    Wish,
    Habit,
    Usage,
    /// Not true any more and soon deleted.
    Over,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// The app gives it back when something is to be done about this.
    pub id: String,
    pub kind: Kind,
    pub text: String,
    pub reason: String,
    /// `None` for what can only be forgotten.
    pub is_locked: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Page {
    pub rows: Vec<Row>,
    /// What speech recognition has to expect: people and places the owner speaks of, and the apps on his phone.
    pub names: Vec<String>,
}

/// What the owner does on the page.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Correction {
    Forget { id: String },
    Change { id: String, text: String },
    Lock { id: String, is_locked: bool },
    ForgetEverything,
}

/// What was forgotten just now, so that the app can clear it out of what it keeps itself.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct Forgotten {
    pub words: Vec<String>,
    pub is_everything: bool,
}

impl Forgotten {
    pub fn and(self, more: Self) -> Self {
        Self { words: self.words.into_iter().chain(more.words).collect(), is_everything: self.is_everything || more.is_everything }
    }
}

/// What a row is about.
#[derive(Debug, Clone, PartialEq)]
pub enum Thing {
    Fact(u32),
    /// By its pattern.
    Habit(String),
    /// How a long request was done, by his words.
    Way(String),
    /// What an app looks like, by its bundle id.
    Map(String),
    /// An app in the diary of use, by its bundle id.
    Use(String),
}

impl Thing {
    fn id(&self) -> String {
        match self {
            Self::Fact(id) => format!("fact:{id}"),
            Self::Habit(pattern) => format!("habit:{pattern}"),
            Self::Way(said) => format!("way:{said}"),
            Self::Map(app) => format!("map:{app}"),
            Self::Use(app) => format!("use:{app}"),
        }
    }

    pub fn read(id: &str) -> Option<Self> {
        match id.split_once(':')? {
            ("fact", id) => id.parse().ok().map(Self::Fact),
            ("habit", pattern) => Some(Self::Habit(pattern.to_owned())),
            ("way", said) => Some(Self::Way(said.to_owned())),
            ("map", app) => Some(Self::Map(app.to_owned())),
            ("use", app) => Some(Self::Use(app.to_owned())),
            _ => None,
        }
    }
}

/// "In" and "until" for each month, which follow the sound of its name: "Aralık'ta", "Aralık'a".
const ENDINGS: [(&str, &str); 12] =
    [("ta", "a"), ("ta", "a"), ("ta", "a"), ("da", "a"), ("ta", "a"), ("da", "a"), ("da", "a"), ("ta", "a"), ("de", "e"), ("de", "e"), ("da", "a"), ("ta", "a")];

fn in_turkish(day: Date) -> (&'static str, &'static str, &'static str) {
    let at = usize::try_from(day.month() - 1).unwrap_or_default();
    (MONTHS[at].turkish, ENDINGS[at].0, ENDINGS[at].1)
}

/// "25 Aralık'ta", and in another year "25 Aralık 2025 günü"
fn on(day: Date, today: Date) -> String {
    let (name, at, _) = in_turkish(day);
    match (Language::now(), day.year() == today.year()) {
        (Language::Turkish, true) => format!("{} {name}'{at}", day.day()),
        (Language::Turkish, false) => format!("{} {name} {} günü", day.day(), day.year()),
        (Language::English, true) => format!("on {} {}", month(day.month()), day.day()),
        (Language::English, false) => format!("on {} {}, {}", month(day.month()), day.day(), day.year()),
    }
}

/// "27 Aralık'a kadar"
fn until(day: Date) -> String {
    let (name, _, to) = in_turkish(day);
    match Language::now() {
        Language::Turkish => format!("{} {name}'{to} kadar", day.day()),
        Language::English => format!("until {} {}", month(day.month()), day.day()),
    }
}

fn reason(fact: &Fact, today: Date) -> String {
    // he sees everything, also a name that the sentence leaves out
    let whom = fact.name.as_ref().filter(|name| !fact::says(&fact.text, &name.means)).map(|name| format!("“{}”: {}. ", name.said, name.means)).unwrap_or_default();
    if !fact::is_live(fact, today) {
        return say!("{whom}{} bitti.", "{whom}This ended {}.", on(fact.ended.or(fact.until).unwrap_or(today), today));
    }
    let since = on(fact.since, today);
    let quote = if fact.quote.is_empty() { ".".to_owned() } else { format!(": “{}”", fact.quote) };
    let why = match fact.source {
        Source::Said => say!("{since} dedin{quote}", "You said so {since}{quote}"),
        Source::Written => say!("{since} sen yazdın.", "You wrote it {since}."),
        Source::Confirmed => say!("{since} onayladın{quote}", "You confirmed it {since}{quote}"),
        Source::Counted => say!("Öğrendim: {}.", "I noticed: {}.", fact.quote),
    };
    let until = fact.until.map(|day| say!(" {} geçerli.", " It holds {}.", until(day))).unwrap_or_default();
    format!("{whom}{why}{until}")
}

fn kind(fact: &Fact, today: Date, catalog: &Catalog) -> Kind {
    let is_app = || fact::is_app_slot(fact) || fact.name.as_ref().is_some_and(|name| catalog.to_open(&name.means).is_some());
    match (fact.source, &fact.name) {
        _ if !fact::is_live(fact, today) => Kind::Over,
        _ if is_app() => Kind::App,
        (Source::Counted, _) => Kind::Usage,
        (_, Some(_)) => Kind::Person,
        (_, None) => Kind::Wish,
    }
}

/// Everything there is, the newest of each kind first.
pub fn page(memory: &Memory, habits: &[Habit], ways: &[Habit], atlas: &Atlas, diary: &Diary, catalog: &Catalog, today: Date) -> Page {
    let of_fact = |fact: &Fact| Row {
        id: Thing::Fact(fact.id).id(),
        kind: kind(fact, today, catalog),
        text: fact.text.clone(),
        reason: reason(fact, today),
        is_locked: fact::is_live(fact, today).then_some(fact.is_locked),
    };
    let of_habit = |habit: &Habit| Row {
        id: Thing::Habit(habit.pattern.clone()).id(),
        kind: Kind::Habit,
        text: habit.pattern.replace('*', "…"),
        reason: say!("En son {} işe yaradı.", "It last worked {}.", on(habit.last.date(), today)),
        is_locked: None,
    };
    let of_way = |gone: &Habit| Row {
        id: Thing::Way(gone.pattern.clone()).id(),
        kind: Kind::Habit,
        text: gone.pattern.clone(),
        reason: say!("En son {} işe yaradı. Benzerini istediğinde düşünen yapay zekâya bu adımlar da söylenir: {}", "It last worked {}. When you ask for something like it, whichever AI thinks is told these steps, too: {}", on(gone.last.date(), today), precedent::told(gone)),
        is_locked: None,
    };
    // what makes a way quick is listed with the ways that are known
    let of_map = |map: &Map| Row {
        id: Thing::Map(map.app.clone()).id(),
        kind: Kind::Habit,
        text: say!("{}: sayfaları ve düğmeleri", "{}: its pages and buttons", catalog.name(&map.app).unwrap_or(&map.app)),
        reason: say!("En son {} gördüm. Yalnızca uygulamanın kendi adları, içindekiler değil.", "I last saw it {}. Only the app's own names, nothing of what is in it.", on(map.last, today)),
        is_locked: None,
    };
    let of_use = |(app, name, much): (String, String, String)| Row { id: Thing::Use(app).id(), kind: Kind::Usage, text: name, reason: format!("{much}."), is_locked: None };
    // another way of saying it goes with it
    let mut newest: Vec<&Habit> = habits.iter().filter(|habit| habit.of.is_none()).collect();
    newest.sort_by_key(|habit| std::cmp::Reverse(habit.last));
    let used = usage::week(diary, today, &|app| catalog.name(app).map(str::to_owned));
    let mut rows: Vec<Row> = memory.facts.iter().rev().map(of_fact).chain(newest.into_iter().map(of_habit)).chain(ways.iter().rev().map(of_way)).chain(atlas.maps.iter().map(of_map)).chain(used.into_iter().map(of_use)).collect();
    rows.sort_by_key(|row| row.kind);
    Page { rows, names: spoken(memory, diary, catalog, today) }
}

/// Apple asks for no more than so many, of one or two words each.
const MOST_NAMES: usize = 100;
const LONGEST_NAME: usize = 2;

/// First what he speaks of, then the apps on his phone, those he used last before the others.
fn spoken(memory: &Memory, diary: &Diary, catalog: &Catalog, today: Date) -> Vec<String> {
    let live: Vec<&Fact> = memory.facts.iter().filter(|fact| fact::is_live(fact, today)).collect();
    let named = live.iter().filter_map(|fact| fact.name.as_ref()).flat_map(|name| [name.said.clone(), name.means.clone()]);
    let things = live.iter().flat_map(|fact| fact::proper_names(&fact.text));
    let used: Vec<String> = usage::week(diary, today, &|app| catalog.name(app).map(str::to_owned)).into_iter().map(|(_, name, _)| name).collect();
    // iOS understands the names of its own apps anyway
    let mut apps = catalog.others();
    apps.sort_by_key(|name| used.iter().position(|used| used == name).unwrap_or(used.len()));
    let short = |name: String| {
        let words: Vec<&str> = name.split([' ', ',']).filter(|word| !word.is_empty()).collect();
        // of a long name each word that is a name itself
        if words.len() <= LONGEST_NAME { vec![words.join(" ")] } else { words.into_iter().filter(|word| fact::is_proper(word) && word.chars().count() > 3).map(str::to_owned).collect() }
    };
    let mut seen = std::collections::HashSet::new();
    named.chain(things).chain(apps).flat_map(short).filter(|name| !name.is_empty() && seen.insert(fold(name))).take(MOST_NAMES).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::catalog::App;
    use crate::core::fact::{Name, New};
    use crate::core::habit;
    use crate::core::usage::Use;
    use jiff::civil::{DateTime, date};

    const TODAY: Date = date(2026, 12, 25);

    fn catalog() -> Catalog {
        let app = |bundle_id: &str, name: &str| App { bundle_id: bundle_id.into(), name: name.into(), schemes: Vec::new() };
        Catalog::new(vec![app("com.spotify.client", "Spotify"), app("fi.foodora", "Foodora"), app("com.apple.Maps", "Maps")])
    }

    fn new(text: &str, slot: &str, name: Option<(&str, &str)>, source: Source) -> New {
        let name = name.map(|(said, means)| Name { said: said.into(), means: means.into() });
        New { text: text.into(), slot: Some(slot.into()), name, quote: "bundan sonra böyle".into(), source, until: None, is_on_purpose: true, asked: Vec::new() }
    }

    fn memory(news: &[New], day: Date) -> Memory {
        news.iter().fold(Memory::default(), |memory, new| fact::learned(&memory, new, day))
    }

    #[test]
    fn everything_is_there_with_its_reason() {
        let facts = [
            new("Annem dediğin kişi Fatma Hanım.", "mother contact", Some(("annem", "Fatma Hanım")), Source::Said),
            new("Müzik için Spotify kullanıyorsun.", "music app", None, Source::Written),
            new("Karga deyince Foodora'yı kastediyorsun.", "karga", Some(("karga", "Foodora")), Source::Confirmed),
            new("Kahveyi sütlü içiyorsun.", "coffee", None, Source::Said),
            New { quote: "son iki haftada 6 gün, bunun 5 günü sabah".into(), ..new("Sabahları çoğunlukla Yle açıyorsun.", "routine fi.yle.app", None, Source::Counted) },
            New { until: Some(date(2026, 12, 27)), ..new("Bu hafta Helsinki'desin.", "", None, Source::Said) },
            New { quote: String::new(), ..new("Annene hep WhatsApp'tan yazılıyor.", "mother messaging", Some(("annem", "Fatma Hanım")), Source::Said) },
        ];
        let memory = fact::ended(&memory(&facts, date(2026, 12, 24)), &[4], TODAY);
        let habits = habit::learned(&[], "WhatsApp'tan *'ye * yaz", vec!["look".into()], "2026-10-03T10:00:00".parse::<DateTime>().unwrap_or_default());
        let diary = Diary { uses: vec![Use { at: TODAY.at(10, 0, 0, 0), app: "com.apple.Maps".into() }], counted: None };
        let page = page(&memory, &habits, &[], &Atlas::default(), &diary, &catalog(), TODAY);
        let rows: Vec<(Kind, &str, &str)> = page.rows.iter().map(|row| (row.kind, row.text.as_str(), row.reason.as_str())).collect();
        assert_eq!(
            rows,
            [
                (Kind::Person, "Annene hep WhatsApp'tan yazılıyor.", "“annem”: Fatma Hanım. 24 Aralık'ta dedin."),
                (Kind::Person, "Annem dediğin kişi Fatma Hanım.", "24 Aralık'ta dedin: “bundan sonra böyle”"),
                (Kind::App, "Karga deyince Foodora'yı kastediyorsun.", "24 Aralık'ta onayladın: “bundan sonra böyle”"),
                (Kind::App, "Müzik için Spotify kullanıyorsun.", "24 Aralık'ta sen yazdın."),
                (Kind::Wish, "Bu hafta Helsinki'desin.", "24 Aralık'ta dedin: “bundan sonra böyle” 27 Aralık'a kadar geçerli."),
                (Kind::Habit, "WhatsApp'tan …'ye … yaz", "En son 3 Ekim'de işe yaradı."),
                (Kind::Usage, "Sabahları çoğunlukla Yle açıyorsun.", "Öğrendim: son iki haftada 6 gün, bunun 5 günü sabah."),
                (Kind::Usage, "Harita", "Son 7 günde 1 gün, 1 kez."),
                (Kind::Over, "Kahveyi sütlü içiyorsun.", "25 Aralık'ta bitti."),
            ]
        );
        assert_eq!(page.names, ["annem", "Fatma Hanım", "karga", "Foodora", "Spotify", "Yle", "Helsinki", "WhatsApp"]);
        assert_eq!(on(date(2025, 9, 5), TODAY), "5 Eylül 2025 günü");
    }

    #[test]
    fn a_row_leads_back_to_what_it_is_about() {
        for thing in [Thing::Fact(12), Thing::Habit("Saat 7:30'da * aç".into()), Thing::Map("com.apple.Maps".into()), Thing::Use("com.apple.Maps".into())] {
            assert_eq!(Thing::read(&thing.id()), Some(thing));
        }
        for wrong in ["", "fact", "fact:", "fact:x", "plan:1"] {
            assert_eq!(Thing::read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn long_names_are_expected_word_by_word() {
        let memory = memory(&[new("İş yerin Oulu Teknoloji Parkı'nda.", "work", Some(("iş yeri", "Oulu Teknoloji Parkı, B kapısı")), Source::Said)], TODAY);
        assert_eq!(spoken(&memory, &Diary::default(), &Catalog::default(), TODAY), ["iş yeri", "Oulu", "Teknoloji", "Parkı"]);
    }

    #[test]
    fn the_apps_on_the_phone_come_after_what_he_speaks_of() {
        let memory = memory(&[new("Annem dediğin kişi Fatma Hanım.", "mother contact", Some(("annem", "Fatma Hanım")), Source::Said)], TODAY);
        let used = |app: &str| Use { at: TODAY.at(10, 0, 0, 0), app: app.into() };
        let diary = Diary { uses: vec![used("fi.foodora"), used("com.apple.Maps")], counted: None };
        assert_eq!(spoken(&memory, &diary, &catalog(), TODAY), ["annem", "Fatma Hanım", "Foodora", "Spotify"]);
        // a phone full of apps does not push out whom he speaks of
        let many = (0..200).map(|n| App { bundle_id: format!("test.app{n}"), name: format!("App{n}"), schemes: Vec::new() }).collect();
        let names = spoken(&memory, &Diary::default(), &Catalog::new(many), TODAY);
        assert_eq!((names.len(), names[1].as_str()), (100, "Fatma Hanım"));
    }
}
