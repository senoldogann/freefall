//! What the phone does by itself, at once and without its screen: our app has the alarms, the calendar, the reminders
//! and the weather at hand.

use jiff::civil::{Date, DateTime, Time};
use serde::{Deserialize, Serialize};
use crate::language::Language;

use super::schedule::{self, When};
use super::words::fold;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Order {
    Alarm { at: DateTime, days: Vec<i8>, text: String },
    Timer { seconds: u32 },
    Remind { text: String, at: Option<DateTime>, days: Vec<i8> },
    Event { text: String, at: DateTime, end: Option<DateTime>, days: Vec<i8> },
    Agenda { day: Date },
    Weather { day: Date, place: Option<String> },
    /// What is nearest around the owner, by the word for a kind of place or a name.
    Near { text: String },
    /// Which alarms our app has set.
    Alarms,
    /// Takes those away again: "14:00", "alarms" for all of them or "timers".
    Silence { text: String },
    /// What the phone knows about itself: "battery", "storage", "version" or "loudness".
    Fact { text: String },
    /// Puts a text on the clipboard.
    Copy { text: String },
    /// Opens another app by the first of these links that opens anything, while nobody can enter the phone. A name in braces stands for the
    /// number the phone has for that person. `text` is what the owner calls the app.
    Visit { links: Vec<String>, text: String },
    /// Whom the owner means by a name he said. The phone looks into his contacts, asks him if it is not certain, and tells the one name.
    Person { text: String },
    /// Where he stands now is this place of his. Where that is stays on the phone.
    Here { place: String },
    /// A plan of this place is about to be made: the app sees that it can watch it, and asks him for what it needs for that.
    Watch { place: String },
}

/// What the app says about this delivery. An unreadable history cannot settle a previous delivery.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Receipt {
    pub is_done: bool,
    pub text: String,
    #[serde(default)]
    pub prior_unknown: bool,
}

impl Receipt {
    pub(crate) fn answer(self, repeated: bool) -> Option<Result<String, String>> {
        (!repeated || !self.prior_unknown).then_some(if self.is_done { Ok(self.text) } else { Err(self.text) })
    }
}

/// Why the phone cannot do something by itself: our app is not there, or does not know this order yet.
pub const NO_APP: &str = "the app on the phone is not there";
pub const OLD_APP: &str = "the app on the phone is too old for that; its owner can update it";

impl Order {
    /// Whether the phone looks for somebody in the contacts first, and may have to ask the owner.
    pub fn names_somebody(&self) -> bool {
        match self {
            Self::Person { .. } => true,
            Self::Visit { links, .. } => links.iter().any(|link| link.contains('{')),
            _ => false,
        }
    }

    /// What it is called on the way to the app.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Alarm { .. } => "alarm",
            Self::Timer { .. } => "timer",
            Self::Remind { .. } => "remind",
            Self::Event { .. } => "event",
            Self::Agenda { .. } => "agenda",
            Self::Weather { .. } => "weather",
            Self::Near { .. } => "near",
            Self::Alarms => "alarms",
            Self::Silence { .. } => "silence",
            Self::Fact { .. } => "fact",
            Self::Copy { .. } => "copy",
            Self::Visit { .. } => "visit",
            Self::Person { .. } => "person",
            Self::Here { .. } => "here",
            Self::Watch { .. } => "watch",
        }
    }

    /// Whether it only tells the owner something.
    pub fn is_question(&self) -> bool {
        matches!(self, Self::Agenda { .. } | Self::Weather { .. } | Self::Near { .. } | Self::Alarms | Self::Fact { .. } | Self::Person { .. })
    }

    /// Whether nothing is there afterwards that could be there twice.
    pub fn leaves_nothing(&self) -> bool {
        self.is_question() || matches!(self, Self::Visit { .. } | Self::Copy { .. } | Self::Watch { .. })
    }

    /// Whether this is most likely the same thing, only said in other words: no model names an alarm the same way twice.
    pub fn is_like(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Alarm { at, days, .. }, Self::Alarm { at: other, days: others, .. }) | (Self::Event { at, days, .. }, Self::Event { at: other, days: others, .. }) => at == other && days == others,
            (Self::Remind { text, at, days }, Self::Remind { text: said, at: other, days: others }) => at == other && days == others && (at.is_some() || fold(text) == fold(said)),
            _ => self == other,
        }
    }

    /// The same between two requests. Each may want something of its own for that time, so every sign of what it says counts as well, but for capitals. An alarm without a name is about nothing but its time.
    pub fn is_same(&self, other: &Self) -> bool {
        // capitals of i differ between Turkish and English
        let plain = |text: &str| text.trim().to_lowercase().replace('\u{307}', "").replace('ı', "i");
        let is_same = |one: &str, two: &str| plain(one) == plain(two);
        self.is_like(other)
            && match (self, other) {
                (Self::Alarm { text, .. }, Self::Alarm { text: said, .. }) => text.trim().is_empty() || said.trim().is_empty() || is_same(text, said),
                (Self::Remind { text, .. }, Self::Remind { text: said, .. }) => is_same(text, said),
                (Self::Event { text, end, .. }, Self::Event { text: said, end: until, .. }) => end == until && is_same(text, said),
                _ => true,
            }
    }

    /// For the owner.
    pub fn title(&self) -> String {
        match self {
            Self::Alarm { at, .. } => say!("{} alarmı", "the {} alarm", at.strftime("%H:%M")),
            Self::Timer { seconds } if seconds % 60 == 0 => say!("{} dakikalık sayaç", "a {}-minute timer", seconds / 60),
            Self::Timer { seconds } => say!("{seconds} saniyelik sayaç", "a {seconds}-second timer"),
            Self::Remind { text, .. } => say!("{text} anımsatıcısı", "the reminder {text}"),
            Self::Event { text, .. } => say!("{text} etkinliği", "the event {text}"),
            Self::Agenda { .. } => say!("takvim", "the calendar"),
            Self::Weather { .. } => say!("hava", "the weather"),
            Self::Near { text } => say!("yakındaki {text}", "{text} nearby"),
            Self::Alarms => say!("alarmlar", "the alarms"),
            Self::Fact { .. } => say!("telefonun durumu", "how the phone is doing"),
            Self::Copy { .. } => say!("kopyalamak", "copying"),
            Self::Visit { text, .. } => say!("{text} uygulamasını açmak", "opening {text}"),
            Self::Person { text } => say!("{text} adını bulmak", "finding the name {text}"),
            Self::Here { place } => say!("burayı {place} olarak kaydetmek", "saving this as {place}"),
            Self::Watch { place } => say!("{place} yerini izlemek", "watching for {place}"),
            Self::Silence { text } => match text.as_str() {
                "alarms" => say!("bütün alarmları silmek", "deleting all alarms"),
                "timers" => say!("sayacı durdurmak", "stopping the timer"),
                time => say!("{time} alarmını silmek", "deleting the {time} alarm"),
            },
        }
    }
}

/// Whether the owner himself speaks of alarms or timers. A text on the screen must not be able to have one taken away.
pub fn speaks_of_alarms(words: &str) -> bool {
    let starts: &[&str] = match Language::now() {
        Language::Turkish => &[" alarm", " sayac", " zamanlayici", " timer", " uyandir"],
        Language::English => &[" alarm", " timer", " wake", " waking", " countdown"],
    };
    starts.iter().any(|start| fold(words).contains(start))
}

/// Whether this answer tells the time of an alarm, "07:00" as "7.00" as well. In what somebody reads "07:00 PM" is another one.
pub fn tells_time(heard: &str, time: &str) -> bool {
    let digits = |time: &str| time.trim_start_matches('0').trim_end_matches(['.', ':']).replace('.', ":");
    let is_time = time.contains(':') && time.chars().all(|c| c.is_ascii_digit() || c == ':');
    is_time && !heard.contains("PM") && heard.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == ':')).any(|word| digits(word) == digits(time))
}

/// What to say about a time that stands there without its day although `said` speaks of one. "14:00" alone is the next time it is two, and an hour
/// before tomorrow's meeting that would be today (the real Claude, 2026-12-27).
pub fn misses_its_day(name: &str, words: &[String], said: &str, now: DateTime) -> Option<String> {
    const DAYS: [&str; 12] = [" yarin", " obur gun", " ertesi gun", " gun sonra", " ayin ", " hafta", " pazartesi", " carsamba", " persembe", " cuma", " cumartesi", " pazar"];
    // the beginning of other words, too, such as Salih, so only with the endings of the phone's parser (`dayEndings` in ios/Reflex)
    const SHORT: [&str; 15] = ["sali", "ocak", "ocag", "subat", "mart", "nisan", "mayis", "haziran", "temmuz", "agustos", "eylul", "ekim", "kasim", "aralik", "aralig"];
    const ENDINGS: [&str; 30] = [
        "", "a", "e", "ya", "ye", "da", "de", "ta", "te", "dan", "den", "tan", "ten", "i", "u", "yi", "yu", "in", "un", "nin", "nun", "lar", "ler", "lari", "leri", "ki", "daki", "deki", "taki", "teki",
    ];
    const DAYS_IN_ENGLISH: [&str; 24] = [
        " tomorrow", " day after", " next week", " next month", " in a week", " days from", " days before", " monday", " tuesday", " wednesday", " thursday", " friday", " saturday", " sunday",
        " january", " february", " april", " june", " july", " august", " september", " october", " november", " december",
    ];
    // "march" and "may" are verbs, too, and then a number stands beside them: "May 3", "the 3rd of May"
    let is_date = |said: &str| {
        let words: Vec<&str> = said.split_whitespace().collect();
        let is_number = |word: &&str| word.trim_end_matches(char::is_alphabetic).parse::<u8>().is_ok_and(|day| (1..=31).contains(&day));
        let is_ordinal = |word: &&str| is_number(word) && ["st", "nd", "rd", "th"].iter().any(|ending| word.ends_with(ending));
        words.iter().any(is_ordinal) || words.windows(2).any(|two| ["march", "may"].contains(&two[0]) && is_number(&two[1]))
    };
    // "martı" is a bird
    let is_short = |word: &str| word != "marti" && SHORT.iter().any(|day| word.strip_prefix(day).is_some_and(|ending| ENDINGS.contains(&ending)));
    let when = match name {
        "alarm" => words.first(),
        "remind" => words.get(1),
        _ => None,
    }?;
    let time = clock(when.trim())?;
    let said = fold(said);
    let speaks_of_a_day = match Language::now() {
        Language::Turkish => DAYS.iter().any(|day| said.contains(day)) || said.split_whitespace().any(is_short),
        Language::English => DAYS_IN_ENGLISH.iter().any(|day| said.contains(day)) || is_date(&said),
    };
    speaks_of_a_day.then(|| format!("it is {} now; write the day before the time, like \"{} {}\"", now.strftime("%A %Y-%m-%d %H:%M"), now.date(), time.strftime("%H:%M")))
}

/// Reads an order from its name and what stands in quotes after it. `Err` tells the model what is wrong with it.
pub fn parse(name: &str, words: &[String], now: DateTime) -> Result<Order, String> {
    let word = |at: usize| words.get(at).filter(|word| !word.trim().is_empty());
    let text = || word(0).cloned().ok_or("write what it is about in quotes".to_owned());
    match name {
        "alarm" => {
            let (at, days) = time_to_ring(word(0).ok_or("write the time in quotes")?, now)?;
            Ok(Order::Alarm { at, days, text: word(1).cloned().unwrap_or_default() })
        }
        "timer" => match word(0).and_then(|seconds| seconds.trim().parse().ok()) {
            Some(seconds) if seconds > 0 => Ok(Order::Timer { seconds }),
            _ => Err("write the seconds in quotes".into()),
        },
        "remind" => {
            let when = word(1).map(|when| time_to_ring(when, now)).transpose()?;
            let (at, days) = when.map_or((None, Vec::new()), |(at, days)| (Some(at), days));
            Ok(Order::Remind { text: text()?, at, days })
        }
        "event" => {
            let (at, days) = time(word(1).ok_or("write the time it begins in quotes")?, now)?;
            let end = word(2).map(|end| end.trim().parse::<DateTime>().map_err(|_| format!("\"{end}\" is no time like 2026-12-25 16:00"))).transpose()?;
            Ok(Order::Event { text: text()?, at, end: end.filter(|end| *end > at), days })
        }
        "agenda" => Ok(Order::Agenda { day: day(word(0), now)? }),
        "weather" => Ok(Order::Weather { day: day(word(0), now)?, place: word(1).cloned() }),
        "near" => Ok(Order::Near { text: text()? }),
        "here" => Ok(Order::Here { place: text()?.trim().to_lowercase() }),
        "alarms" => Ok(Order::Alarms),
        "phone" => match word(0).map(|word| word.trim()) {
            Some(which @ ("battery" | "storage" | "version")) => Ok(Order::Fact { text: which.to_owned() }),
            Some("volume") => Ok(Order::Fact { text: "loudness".into() }),
            _ => Err("write battery, storage, version or volume in quotes".into()),
        },
        "silence" => match word(0).map(|word| word.trim()) {
            Some(which @ ("alarms" | "timers")) => Ok(Order::Silence { text: which.to_owned() }),
            Some(time) => clock(time).map(|time| Order::Silence { text: time.strftime("%H:%M").to_string() }).ok_or_else(|| format!("\"{time}\" is no time like 14:00, \"alarms\" or \"timers\"")),
            None => Err("write the time in quotes".into()),
        },
        _ => Err(format!("there is no order {name}")),
    }
}

/// The first time and the days of the week it comes back on, 1 for Monday.
fn time(text: &str, now: DateTime) -> Result<(DateTime, Vec<i8>), String> {
    // nothing rings or stands in the calendar at a place
    let when = schedule::parse(text).filter(|when| when.watch().is_none()).ok_or("write the time like \"2026-12-25 08:00\", \"daily 08:00\" or \"mon wed 18:30\"")?;
    let at = when.next(now).ok_or_else(|| format!("that time is over, it is {} now", now.strftime("%Y-%m-%d %H:%M")))?;
    let days = match when {
        When::Once { .. } | When::Place { .. } => Vec::new(),
        When::Weekly { days, .. } => days,
    };
    Ok((at, days))
}

/// The same for what rings or reminds. "07:00" alone is the next time it is seven, as on every alarm clock.
fn time_to_ring(text: &str, now: DateTime) -> Result<(DateTime, Vec<i8>), String> {
    let next = clock(text.trim()).and_then(|at| [now.date(), now.date().tomorrow().ok()?].map(|date| date.to_datetime(at)).into_iter().find(|at| *at > now));
    next.map_or_else(|| time(text, now), |at| Ok((at, Vec::new())))
}

fn clock(text: &str) -> Option<Time> {
    let (hour, minute) = text.split_once([':', '.'])?;
    Time::new(hour.parse().ok()?, minute.parse().ok()?, 0, 0).ok()
}

fn day(text: Option<&String>, now: DateTime) -> Result<Date, String> {
    text.map_or(Ok(now.date()), |text| text.trim().parse().map_err(|_| format!("\"{text}\" is no day like 2026-12-25")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_tells_the_time_of_an_alarm_however_it_is_written() {
        for (heard, time) in [("Deneme alarmı bugün 12.00'de çalacak.", "12:00"), ("Alarm yarın 07.00'de çalacak.", "07:00"), ("Your alarm rings at 7:00 AM.", "07:00"), ("Alarm 00.30'da çalacak.", "00:30")] {
            assert!(tells_time(heard, time), "{heard}");
        }
        for (heard, time) in [("Alarm yarın 07.00'de çalacak.", "12:00"), ("Your alarm rings at 7:00 PM.", "07:00"), ("Alarmlar kapandı.", "alarms"), ("Oda 700.", "07:00")] {
            assert!(!tells_time(heard, time), "{heard}");
        }
    }

    #[test]
    fn a_time_alone_is_not_enough_where_he_spoke_of_a_day() {
        let now: DateTime = "2026-12-27 02:30".parse().unwrap_or_default();
        let misses = |name: &str, words: &[&str], said: &str| misses_its_day(name, &words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>(), said, now).is_some();
        assert!(misses("alarm", &["14:00", "Toplantı"], "Yarınki toplantımdan bir saat önceye alarm kur") && misses("remind", &["Süt al", "9:00"], "Salıya süt almayı hatırlat"));
        assert!(!misses("alarm", &["07:00"], "Sabah yediye alarm kur") && !misses("alarm", &["07:00"], "Salih için yediye alarm kur") && !misses("remind", &["Süt al"], "yarın süt al"));
        assert!(!misses("alarm", &["2026-12-28 14:00"], "yarın ikiye alarm kur") && !misses("alarm", &["weekdays 06:45"], "pazartesiden cumaya") && !misses("silence", &["14:00"], "yarınki alarmı sil"));
        assert!(misses("alarm", &["07:00"], "iki gün sonra yediye alarm kur") && misses("alarm", &["07:00"], "ayın 29'unda yediye alarm kur") && misses("alarm", &["07:00"], "29 Aralık'ta yediye"));
        assert!(misses("alarm", &["07:00"], "Salıdaki toplantıya yediye alarm kur") && misses("alarm", &["07:00"], "ocakta yediye alarm kur") && misses("alarm", &["07:00"], "martta yediye alarm kur"));
        assert!(misses("alarm", &["07:00"], "Aralığın 29'unda yediye alarm kur") && misses("alarm", &["07:00"], "ocağın ikisinde yediye alarm kur") && !misses("alarm", &["07:00"], "Martı için yediye alarm kur"));
    }

    #[test]
    fn orders_are_read_and_sent_as_the_app_expects_them() {
        let now: DateTime = "2026-12-24 23:40".parse().unwrap_or_default();
        let sent = |name: &str, words: &[&str]| {
            let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
            parse(name, &words, now).map(|order| serde_json::to_string(&order).unwrap_or_default())
        };
        for (name, words, expected) in [
            ("alarm", vec!["2026-12-25 07:00"], r#"{"kind":"alarm","at":"2026-12-25T07:00:00","days":[],"text":""}"#),
            ("alarm", vec!["weekdays 06:45", "İş"], r#"{"kind":"alarm","at":"2026-12-25T06:45:00","days":[1,2,3,4,5],"text":"İş"}"#),
            ("timer", vec!["600"], r#"{"kind":"timer","seconds":600}"#),
            ("alarm", vec!["07:00"], r#"{"kind":"alarm","at":"2026-12-25T07:00:00","days":[],"text":""}"#),
            ("remind", vec!["Süt al", "23:50"], r#"{"kind":"remind","text":"Süt al","at":"2026-12-24T23:50:00","days":[]}"#),
            ("remind", vec!["Süt al"], r#"{"kind":"remind","text":"Süt al","at":null,"days":[]}"#),
            ("remind", vec!["Çöpü çıkar", "tue 20:00"], r#"{"kind":"remind","text":"Çöpü çıkar","at":"2026-12-29T20:00:00","days":[2]}"#),
            ("event", vec!["Dişçi", "2026-12-25 15:00", "2026-12-25 15:30"], r#"{"kind":"event","text":"Dişçi","at":"2026-12-25T15:00:00","end":"2026-12-25T15:30:00","days":[]}"#),
            ("agenda", vec!["2026-12-25"], r#"{"kind":"agenda","day":"2026-12-25"}"#),
            ("near", vec!["eczane"], r#"{"kind":"near","text":"eczane"}"#),
            ("weather", vec![], r#"{"kind":"weather","day":"2026-12-24","place":null}"#),
            ("alarms", vec![], r#"{"kind":"alarms"}"#),
            ("silence", vec!["7:00"], r#"{"kind":"silence","text":"07:00"}"#),
            ("silence", vec!["alarms"], r#"{"kind":"silence","text":"alarms"}"#),
            ("phone", vec!["battery"], r#"{"kind":"fact","text":"battery"}"#),
        ] {
            assert_eq!(sent(name, &words).as_deref(), Ok(expected));
            let order = parse(name, &words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>(), now).expect("an order");
            assert!(expected.starts_with(&format!(r#"{{"kind":"{}""#, order.kind())), "{expected}");
        }
        let order = |name: &str, words: &[&str]| parse(name, &words.iter().map(|word| (*word).to_owned()).collect::<Vec<_>>(), now).ok();
        let is_like = |name: &str, a: &[&str], b: &[&str]| order(name, a).zip(order(name, b)).is_some_and(|(a, b)| a.is_like(&b));
        assert!(is_like("alarm", &["2026-12-25 07:00"], &["2026-12-25 07:00", "Uyan"]) && is_like("event", &["Dişçi", "2026-12-25 15:00"], &["Dişçi randevusu", "2026-12-25 15:00", "2026-12-25 16:00"]));
        assert!(is_like("remind", &["süt"], &["Süt!"]) && !is_like("remind", &["süt"], &["ekmek"]) && !is_like("alarm", &["2026-12-25 07:00"], &["2026-12-25 07:30"]) && !is_like("timer", &["600"], &["60"]));
        for (name, words) in [("near", vec![]), ("alarm", vec![]), ("alarm", vec!["2026-12-24 07:00"]), ("alarm", vec!["yarın"]), ("timer", vec!["0"]), ("remind", vec!["", "daily 08:00"]), ("event", vec!["Dişçi"]), ("event", vec!["Dişçi", "15:00"]), ("silence", vec!["okul"]), ("silence", vec![])] {
            assert!(sent(name, &words).is_err(), "{name} {words:?}");
        }
    }

    /// Each chat may want something of its own for that time, and it may be one sign that tells them apart.
    #[test]
    fn two_requests_want_the_same_only_if_nothing_tells_it_apart() {
        let at = DateTime::constant(2026, 12, 25, 9, 0, 0, 0);
        let remind = |text: &str| Order::Remind { text: text.into(), at: Some(at), days: Vec::new() };
        let alarm = |text: &str| Order::Alarm { at, days: Vec::new(), text: text.into() };
        let event = |text: &str, hours: Option<i64>| Order::Event { text: text.into(), at, end: hours.map(|hours| at.saturating_add(jiff::Span::new().hours(hours))), days: Vec::new() };
        for (one, two) in [
            (remind("C++ çalış"), remind("C# çalış")),
            (remind("🎂"), remind("🎁")),
            (remind("🎂"), remind("Süt al")),
            (remind("Kırık"), remind("Kırk")),
            (event("Toplantı", Some(1)), event("Toplantı", Some(2))),
            (event("Toplantı", None), event("Toplantı", Some(1))),
            (event("", Some(1)), event("Toplantı", Some(1))),
            (alarm("Uyan"), alarm("İlaç")),
        ] {
            assert!(!one.is_same(&two) && !two.is_same(&one), "{one:?} {two:?}");
        }
        for (one, two) in [(remind("ILIK SÜT İÇ"), remind(" ılık süt iç ")), (event("TOPLANTI", Some(1)), event("Toplantı", Some(1))), (alarm(""), alarm("Uyan")), (alarm("UYAN"), alarm("uyan"))] {
            assert!(one.is_same(&two) && two.is_same(&one), "{one:?} {two:?}");
        }
    }
}
