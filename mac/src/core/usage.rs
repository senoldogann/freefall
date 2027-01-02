//! How the owner uses his phone: which app came to the front when, for four weeks, and what can be counted from that.
//! Nothing else is written down, and nothing at all about apps that are nobody's business.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::time::{Duration, Instant};

use jiff::ToSpan;
use jiff::civil::{Date, DateTime};
use serde::{Deserialize, Serialize};

use super::fact::{New, ROUTINE, Source};
use super::guard::OWN;
use super::words::fold;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Use {
    pub at: DateTime,
    /// The app's bundle id.
    pub app: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Diary {
    pub uses: Vec<Use>,
    /// The last day on which it was counted.
    pub counted: Option<Date>,
}

const DAYS_KEPT: i64 = 28;
/// Whoever comes back to an app within so many minutes has never been away.
const ONE_USE: i64 = 30;

// What is never written down

/// Passwords, cards, health and the diary, all by Apple.
const PRIVATE: [&str; 4] = ["com.apple.Passwords", "com.apple.Passbook", "com.apple.Health", "com.apple.journal"];
/// Apps about money, health, faith and dating that many people have; see `tools/private-apps.py`.
const PRIVATE_BY_CHART: &str = include_str!("private-apps.txt");
/// For all the others.
const PRIVATE_WORDS: [&str; 61] = [
    "bank", "pankki", "wallet", "cuzdan", "kredi", "credit", "finans", "finance", "borsa", "kripto", "crypto", "bitcoin", "sigorta", "insurance", "vakuutus", "saglik", "health", "terveys", "hastane", "hospital",
    "sairaala", "doktor", "doctor", "laakari", "klinik", "clinic", "pregnan", "hamile", "gebelik", "raskaus", "kuran", "quran", "namaz", "ezan", "muslim", "bible", "raamattu", "dating", "password", "parola",
    "tinder", "bumble", "hinge", "grindr", "badoo", "okcupid", "happn", "sober", "casino", "bahis", "iddaa", "veikkaus", "devlet", "uyap", "suomi fi",
    "1password", "bitwarden", "lastpass", "dashlane", "keepass", "authenticator",
];

pub fn is_private(app: &str, name: &str) -> bool {
    let words = format!("{}{}", fold(name), fold(app));
    app == OWN || PRIVATE.contains(&app) || PRIVATE_BY_CHART.lines().any(|line| line == app) || PRIVATE_WORDS.iter().any(|word| words.contains(&format!(" {word}")))
}

// What the agent did itself

/// How long an app that the agent has opened stays there because of it.
const STILL_OURS: Duration = Duration::from_secs(600);
/// The phone tells of a new app in front only when it has stopped moving.
const LATE_NEWS: Duration = Duration::from_secs(3);

/// What came to the front through the agent's own work is no habit of the owner's.
#[derive(Debug, Default)]
pub struct Own {
    work: Option<(Instant, Instant)>,
    opened: HashMap<String, Instant>,
}

impl Own {
    pub fn worked(&mut self, from: Instant, until: Instant) {
        self.work = Some((from, until));
    }

    pub fn opened(&mut self, app: &str, at: Instant) {
        self.opened.insert(app.to_owned(), at);
    }

    /// Whether the agent brought this app to the front, which it remembers for a while.
    pub fn is_own(&mut self, app: &str, at: Instant) -> bool {
        if self.work.is_some_and(|(from, until)| at >= from && at <= until + LATE_NEWS) {
            self.opened(app, at);
            return true;
        }
        self.opened.get(app).is_some_and(|since| at.saturating_duration_since(*since) < STILL_OURS)
    }
}

// Writing down

/// The app that came to the front. While one takes the place of another both are there.
pub fn came_to_front<'a>(before: &[String], now: &'a [String]) -> Option<&'a str> {
    let fresh: Vec<&str> = now.iter().filter(|app| !before.contains(app)).map(String::as_str).collect();
    match (&fresh[..], now) {
        ([only], _) => Some(only),
        // back where he was, as after unlocking
        ([], [only]) => Some(only),
        _ => None,
    }
}

/// The diary with one more use in it. Nothing if it is still the same use: then the diary stays as it is.
pub fn noted(diary: &Diary, app: &str, at: DateTime) -> Option<Diary> {
    let since = at.saturating_sub(ONE_USE.minutes());
    // the latest are at the end, so whoever comes back is found at once
    if diary.uses.iter().rev().any(|used| used.app == app && used.at > since && used.at <= at) {
        return None;
    }
    let kept = tidied(diary, at.date());
    Some(Diary { uses: kept.uses.into_iter().chain([Use { at, app: app.to_owned() }]).collect(), counted: diary.counted })
}

pub fn tidied(diary: &Diary, today: Date) -> Diary {
    let first = today.saturating_sub(DAYS_KEPT.days());
    Diary { uses: diary.uses.iter().filter(|used| used.at.date() >= first).cloned().collect(), counted: diary.counted }
}

pub fn without(diary: &Diary, app: &str) -> Diary {
    Diary { uses: diary.uses.iter().filter(|used| used.app != app).cloned().collect(), counted: diary.counted }
}

// Counting

/// Apps of a kind of which most people use one: its slot, what one does with them, and their ids.
const KINDS: [(&str, &str, &[&str]); 10] = [
    ("music app", "Müzik için", &["com.apple.Music", "com.spotify.client", "com.google.ios.youtubemusic", "com.deezer.Deezer", "com.aspiro.TIDAL", "com.soundcloud.TouchApp", "com.amazon.mp3.AmazonCloudPlayer"]),
    ("navigation app", "Yol tarifi için", &["com.apple.Maps", "com.google.Maps", "com.waze.iphone", "ru.yandex.traffic"]),
    ("browser app", "İnternette gezinmek için", &["com.apple.mobilesafari", "com.google.chrome.ios", "org.mozilla.ios.Firefox", "com.brave.ios.browser", "com.microsoft.msedge", "com.duckduckgo.mobile.ios", "com.opera.OperaTouch", "ru.yandex.mobile.search", "company.thebrowser.ArcMobile2"]),
    ("mail app", "E-posta için", &["com.apple.mobilemail", "com.google.Gmail", "com.microsoft.Office.Outlook", "com.readdle.smartemail", "com.yahoo.Aerogram", "ch.protonmail.protonmail", "ru.yandex.mail"]),
    ("messaging app", "Mesajlaşmak için", &["com.apple.MobileSMS", "net.whatsapp.WhatsApp", "ph.telegra.Telegraph", "org.whispersystems.signal", "com.facebook.Messenger", "com.viber", "com.hammerandchisel.discord"]),
    ("notes app", "Not almak için", &["com.apple.mobilenotes", "net.shinyfrog.bear-iOS", "notion.id", "md.obsidian", "com.evernote.iPhone.Evernote", "com.google.Keep", "com.microsoft.onenote", "com.goodnotesapp.x"]),
    ("video app", "Dizi ve film için", &["com.apple.tv", "com.netflix.Netflix", "com.disney.disneyplus", "com.amazon.aiv.AIVApp", "com.wbd.stream"]),
    ("podcast app", "Podcast için", &["com.apple.podcasts", "au.com.shiftyjelly.podcasts", "fm.overcast.overcast"]),
    ("calendar app", "Takvim için", &["com.apple.mobilecal", "com.google.calendar", "com.flexibits.fantastical2.iphone"]),
    ("task app", "Yapılacaklar için", &["com.apple.reminders", "com.todoist.ios", "com.culturedcode.ThingsiPhone", "com.microsoft.to-do"]),
];

/// How often and on how many days an app was used, the most used one first.
fn tally<'a>(uses: impl Iterator<Item = &'a Use>) -> Vec<(&'a str, usize, usize)> {
    let mut apps: BTreeMap<&str, (usize, BTreeSet<Date>)> = BTreeMap::new();
    for used in uses {
        let (times, days) = apps.entry(used.app.as_str()).or_default();
        *times += 1;
        days.insert(day(used));
    }
    let mut tally: Vec<(&str, usize, usize)> = apps.into_iter().map(|(app, (times, days))| (app, times, days.len())).collect();
    tally.sort_by_key(|(app, times, days)| (std::cmp::Reverse((*days, *times)), *app));
    tally
}

/// Somebody who is awake after midnight is still in the day before.
fn day(used: &Use) -> Date {
    used.at.saturating_sub(5.hours()).date()
}

fn since(diary: &Diary, today: Date, days: i64) -> impl Iterator<Item = &Use> {
    let first = today.saturating_sub(days.days());
    diary.uses.iter().filter(move |used| day(used) >= first)
}

/// The part of the day somebody means by "in the mornings", and how that is said.
fn part(at: DateTime) -> (&'static str, &'static str) {
    match at.hour() {
        5..12 => ("Sabahları", "sabah"),
        12..18 => ("Öğleden sonraları", "öğleden sonra"),
        18..23 => ("Akşamları", "akşam"),
        _ => ("Geceleri", "gece"),
    }
}

/// More would be a list and no knowledge.
const MOST_ROUTINES: usize = 5;

fn counted(text: String, slot: String, evidence: String) -> New {
    New { text, slot: Some(slot), name: None, quote: evidence, source: Source::Counted, until: None, is_on_purpose: false }
}

/// What regular use shows: the app he takes of several of a kind, and those he opens at one time of the day. `name` tells
/// what an app is called and does not know those that are gone.
pub fn count(diary: &Diary, today: Date, name: &dyn Fn(&str) -> Option<String>) -> Vec<New> {
    let week = tally(since(diary, today, 7));
    let usual = KINDS.iter().filter_map(|(slot, purpose, apps)| {
        let mut mine: Vec<&(&str, usize, usize)> = week.iter().filter(|(app, ..)| apps.contains(app)).collect();
        mine.sort_by_key(|(_, times, _)| std::cmp::Reverse(*times));
        let (app, times, days) = mine.first()?;
        let next = mine.get(1).map_or(0, |(_, times, _)| *times);
        // that he takes Apple's own is what everybody assumes
        let is_usual = *times >= 3 && *days >= 2 && *times >= next * 2 && !app.starts_with("com.apple.");
        let name = name(app).filter(|_| is_usual)?;
        Some(counted(format!("{purpose} çoğunlukla {name} açıyorsun."), (*slot).to_owned(), format!("son 7 günde {days} gün, {times} kez")))
    });
    let two_weeks: Vec<&Use> = since(diary, today, 14).collect();
    let routine = |(app, _, days): &(&str, usize, usize)| {
        let mut parts: BTreeMap<(&str, &str), BTreeSet<Date>> = BTreeMap::new();
        for used in two_weeks.iter().filter(|used| used.app == *app) {
            parts.entry(part(used.at)).or_default().insert(day(used));
        }
        let regular: Vec<_> = parts.iter().filter(|(_, on)| on.len() >= 3 && on.len() * 5 >= days * 3).collect();
        // an app that is open all day belongs to no time of it
        let [((when, short), on)] = regular[..] else { return None };
        let name = name(app)?;
        Some(counted(format!("{when} çoğunlukla {name} açıyorsun."), format!("{ROUTINE} {app}"), format!("son iki haftada {days} gün, bunun {} günü {short}", on.len())))
    };
    usual.chain(tally(two_weeks.iter().copied()).iter().filter_map(routine).take(MOST_ROUTINES)).collect()
}

/// The apps of the last seven days: id, name, and how much.
pub fn week(diary: &Diary, today: Date, name: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String, String)> {
    const MOST: usize = 12;
    let line = |(app, times, days): &(&str, usize, usize)| Some(((*app).to_owned(), name(app)?, format!("Son 7 günde {days} gün, {times} kez")));
    tally(since(diary, today, 7)).iter().filter_map(line).take(MOST).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: Date = jiff::civil::date(2026, 12, 25);

    fn name(app: &str) -> Option<String> {
        let names = [("com.spotify.client", "Spotify"), ("com.apple.Music", "Müzik"), ("net.whatsapp.WhatsApp", "WhatsApp"), ("fi.yle.uutiset", "Yle"), ("com.apple.mobilesafari", "Safari"), ("com.google.Maps", "Google Haritalar"), ("com.apple.Maps", "Harita")];
        names.iter().find(|(id, _)| *id == app).map(|(_, name)| (*name).to_owned())
    }

    /// Uses at these hours on each of the last days.
    fn diary(uses: &[(&str, std::ops::RangeInclusive<i64>, &[i8])]) -> Diary {
        let mut all: Vec<Use> = Vec::new();
        for (app, days, hours) in uses {
            for ago in days.clone() {
                let on = TODAY.saturating_sub(ago.days());
                all.extend(hours.iter().map(|hour| Use { at: on.at(*hour, 10, 0, 0), app: (*app).to_owned() }));
            }
        }
        all.sort_by_key(|used| used.at);
        Diary { uses: all, counted: None }
    }

    fn texts(diary: &Diary) -> Vec<String> {
        count(diary, TODAY, &name).into_iter().map(|new| new.text).collect()
    }

    #[test]
    fn regular_use_becomes_something_known() {
        let diary = diary(&[
            ("com.spotify.client", 1..=5, &[8, 13, 20]),
            ("com.apple.Music", 2..=3, &[15]),
            ("net.whatsapp.WhatsApp", 1..=14, &[7, 13, 19, 23]),
            ("fi.yle.uutiset", 1..=6, &[7]),
            ("com.apple.Maps", 1..=4, &[9, 17]),
            // a bundle that is not installed any more
            ("com.deezer.gone", 1..=9, &[7]),
        ]);
        assert_eq!(texts(&diary), ["Müzik için çoğunlukla Spotify açıyorsun.", "Mesajlaşmak için çoğunlukla WhatsApp açıyorsun.", "Sabahları çoğunlukla Yle açıyorsun."]);
        let counts = count(&diary, TODAY, &name);
        assert!(counts.iter().all(|new| new.source == Source::Counted && !new.is_on_purpose));
        assert_eq!((counts[0].quote.as_str(), counts[2].quote.as_str()), ("son 7 günde 5 gün, 15 kez", "son iki haftada 6 gün, bunun 6 günü sabah"));
    }

    #[test]
    fn little_or_mixed_use_says_nothing() {
        // twice is not a habit, one day is not, and neither is one of two that are used alike
        assert!(texts(&diary(&[("com.spotify.client", 1..=2, &[8])])).is_empty());
        assert!(texts(&diary(&[("com.spotify.client", 1..=1, &[8, 13, 20])])).is_empty());
        assert!(texts(&diary(&[("com.google.Maps", 1..=3, &[8, 13]), ("com.apple.Maps", 1..=2, &[9, 17])])).is_empty());
        // what he did weeks ago is over
        assert!(texts(&diary(&[("com.spotify.client", 16..=25, &[8, 13])])).is_empty());
    }

    #[test]
    fn a_night_belongs_to_the_day_before() {
        let late = Diary { uses: vec![Use { at: TODAY.at(0, 40, 0, 0), app: "fi.yle.uutiset".into() }, Use { at: TODAY.saturating_sub(1.days()).at(23, 0, 0, 0), app: "fi.yle.uutiset".into() }], counted: None };
        assert_eq!(week(&late, TODAY, &name), [("fi.yle.uutiset".to_owned(), "Yle".to_owned(), "Son 7 günde 1 gün, 2 kez".to_owned())]);
    }

    #[test]
    fn coming_back_soon_is_one_use_and_four_weeks_are_enough() {
        let at = |text: &str| text.parse::<DateTime>().unwrap_or_default();
        let one = noted(&Diary::default(), "com.spotify.client", at("2026-12-25T10:00:00")).expect("a first use");
        let count = |app: &str, when: &str| noted(&one, app, at(when)).map(|diary| diary.uses.len());
        assert_eq!(count("com.spotify.client", "2026-12-25T10:29:00"), None);
        assert_eq!(count("com.spotify.client", "2026-12-25T10:30:00"), Some(2));
        assert_eq!(count("net.whatsapp.WhatsApp", "2026-12-25T10:01:00"), Some(2));
        assert_eq!(count("net.whatsapp.WhatsApp", "2027-01-22T10:00:00"), Some(2));
        assert_eq!(count("net.whatsapp.WhatsApp", "2027-01-23T10:00:00"), Some(1));
        assert!(without(&one, "com.spotify.client").uses.is_empty());
        // only when and which
        assert_eq!(serde_json::to_string(&one).ok().as_deref(), Some(r#"{"uses":[{"at":"2026-12-25T10:00:00","app":"com.spotify.client"}],"counted":null}"#));
    }

    /// The rule of `noted` said the long way: every entry is looked at from the first one on, and a diary always comes out.
    fn said_in_full(diary: &Diary, app: &str, at: DateTime) -> Diary {
        let since = at.saturating_sub(ONE_USE.minutes());
        if diary.uses.iter().any(|used| used.app == app && used.at > since && used.at <= at) {
            return diary.clone();
        }
        let mut next = tidied(diary, at.date());
        next.uses.push(Use { at, app: app.to_owned() });
        next
    }

    /// Nothing comes out exactly when the diary would have stayed as it was, and otherwise the same diary. Returns the diary after it.
    fn check(diary: &Diary, app: &str, at: DateTime) -> Diary {
        let full = said_in_full(diary, app, at);
        let expected = (full != *diary).then(|| full.clone());
        assert_eq!(noted(diary, app, at), expected, "{app} at {at} after {} uses", diary.uses.len());
        full
    }

    const NOON: DateTime = jiff::civil::datetime(2026, 12, 25, 12, 0, 0, 0);

    fn earlier(seconds: i64) -> DateTime {
        NOON.saturating_sub(seconds.seconds())
    }

    #[test]
    fn the_same_use_ends_after_thirty_minutes_to_the_second() {
        let with = |ago: i64| Diary { uses: vec![Use { at: earlier(ago), app: "a".into() }], counted: Some(TODAY) };
        for (ago, is_same) in [(0, true), (1, true), (29 * 60 + 59, true), (30 * 60, false), (30 * 60 + 1, false), (-1, false), (-86_400, false)] {
            let diary = with(ago);
            check(&diary, "a", NOON);
            assert_eq!(noted(&diary, "a", NOON).is_none(), is_same, "{ago} s ago");
            assert!(noted(&diary, "b", NOON).is_some(), "another app, {ago} s ago");
            check(&diary, "b", NOON);
        }
        assert_eq!(noted(&Diary::default(), "a", NOON).map(|diary| diary.uses.len()), Some(1));
    }

    /// The diary is in the local time of the phone, so it need not be in order: clocks are set back, and somebody flies west.
    #[test]
    fn the_same_use_is_found_wherever_it_stands() {
        let used = |ago: i64, app: &str| Use { at: earlier(ago), app: app.into() };
        let old = 29 * 86_400;
        for uses in [
            vec![used(60, "a"), used(120, "b")],
            vec![used(60, "a"), used(7_200, "b"), used(-7_200, "c")],
            vec![used(-7_200, "a"), used(60, "a"), used(7_200, "a")],
            // what is too old stays as long as nothing new is written down
            vec![used(old, "b"), used(60, "a")],
        ] {
            let diary = Diary { uses, counted: None };
            assert_eq!(noted(&diary, "a", NOON), None, "{diary:?}");
            check(&diary, "a", NOON);
            check(&diary, "new", NOON);
        }
        // the first day that is kept, and the last that is not
        let diary = Diary { uses: vec![used(28 * 86_400 + 12 * 3_600, "a"), used(28 * 86_400 + 12 * 3_600 + 1, "a")], counted: None };
        assert_eq!(check(&diary, "a", NOON).uses.iter().map(|used| used.at).collect::<Vec<_>>(), [diary.uses[0].at, NOON]);
    }

    #[test]
    fn long_and_disorderly_diaries_come_out_the_same() {
        use rand::rngs::StdRng;
        use rand::{Rng, SeedableRng};

        let apps = ["a", "b", "c", "d", "e"];
        for length in [100, 1_000, 4_000] {
            let uses = (0..length).rev().map(|index| Use { at: earlier(index * 600), app: apps[index as usize % apps.len()].into() }).collect();
            let diary = Diary { uses, counted: Some(TODAY) };
            for app in apps.into_iter().chain(["new"]) {
                for late in [0, 1, 29 * 60 + 59, 30 * 60, 30 * 60 + 1, 29 * 86_400] {
                    check(&diary, app, NOON.saturating_add(late.seconds()));
                }
            }
        }
        for seed in 0..20 {
            let mut random = StdRng::seed_from_u64(seed);
            let (mut diary, mut now, mut same) = (Diary::default(), NOON, 0);
            for _ in 0..500 {
                let step = match random.random_range(0..20) {
                    0 => -random.random_range(0..7_200),
                    1 => random.random_range(0..40 * 86_400),
                    2 => 0,
                    3 => 30 * 60 + random.random_range(-1..=1),
                    _ => random.random_range(0..900),
                };
                now = now.saturating_add(step.seconds());
                let app = apps[random.random_range(0..apps.len())];
                let next = check(&diary, app, now);
                same += usize::from(next == diary);
                diary = next;
            }
            assert!((50..450).contains(&same), "both ways are taken, {same} of 500 with seed {seed}");
        }
    }

    #[test]
    fn some_apps_are_nobodys_business() {
        for (app, name) in [
            ("com.apple.Passwords", "Parolalar"),
            ("com.apple.Passbook", "Cüzdan"),
            ("com.apple.Health", "Sağlık"),
            ("fi.op.mobiili.universal", "OP"),
            ("fi.smobiili", "S-mobiili"),
            ("mobile.isbank.iscep", "İşCep"),
            ("fi.kanta.omakanta", "OmaKanta"),
            ("com.cardify.tinder", "Tinder"),
            // not in any chart
            ("com.example.one", "Köy Bankası"),
            ("com.1password.1password", "1Password"),
            ("com.8bit.bitwarden", "Bitwarden"),
            ("com.google.Authenticator", "Authenticator"),
            ("com.example.two", "Ezan Saati"),
            ("com.example.healthapp", "Adım"),
            ("fi.mehilainen.mobileapp.prod", "OmaMehiläinen"),
            ("com.okcupid.app", "OkCupid"),
            ("tr.gov.turkiye.eDevKapisi", "e-Devlet"),
            ("fi.suomi.viestit.prod", "Suomi.fi"),
            (OWN, "Freefall"),
        ] {
            assert!(is_private(app, name), "{name}");
        }
        for (app, name) in [("com.spotify.client", "Spotify"), ("net.whatsapp.WhatsApp", "WhatsApp"), ("com.google.Maps", "Google Maps"), ("com.burbn.instagram", "Instagram"), ("com.apple.mobilesafari", "Safari"), ("com.duolingo.DuolingoMobile", "Duolingo"), ("com.apple.calculator", "Hesap Makinesi")] {
            assert!(!is_private(app, name), "{name}");
        }
    }

    #[test]
    fn what_the_agent_opened_is_no_habit_of_his() {
        let start = Instant::now();
        let after = |seconds: u64| start + Duration::from_secs(seconds);
        let mut own = Own::default();
        assert!(!own.is_own("com.spotify.client", start));
        own.worked(after(10), after(20));
        assert!(!own.is_own("com.spotify.client", after(9)));
        // the news of the last step comes a little late, and the app stays there for a while because of it
        assert!(own.is_own("com.spotify.client", after(22)));
        assert!(own.is_own("com.spotify.client", after(300)));
        assert!(!own.is_own("net.whatsapp.WhatsApp", after(300)));
        assert!(!own.is_own("com.spotify.client", after(700)));
        // one that was opened while he was still speaking
        own.opened("com.apple.Maps", after(1000));
        assert!(own.is_own("com.apple.Maps", after(1001)));
    }

    #[test]
    fn of_two_apps_in_front_the_new_one_counts() {
        let list = |apps: &[&str]| apps.iter().map(|app| (*app).to_owned()).collect::<Vec<_>>();
        assert_eq!(came_to_front(&list(&["a"]), &list(&["a", "b"])), Some("b"));
        assert_eq!(came_to_front(&list(&["a"]), &list(&["b"])), Some("b"));
        // back from the lock screen
        assert_eq!(came_to_front(&list(&["a"]), &list(&["a"])), Some("a"));
        assert_eq!(came_to_front(&list(&["a"]), &[]), None);
        assert_eq!(came_to_front(&list(&["a"]), &list(&["b", "c"])), None);
        assert_eq!(came_to_front(&list(&["a", "b"]), &list(&["a", "b"])), None);
    }
}
