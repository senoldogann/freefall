//! What the phone does by itself, at once and without its screen: our app has the alarms, the calendar, the reminders
//! and the weather at hand.

use jiff::civil::{Date, DateTime, Time};
use serde::{Deserialize, Serialize};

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
}

const WEATHER: &str = "Hava Durumu";

impl Order {
    /// What it is called on the way to the app.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Alarm { .. } => "alarm",
            Self::Timer { .. } => "timer",
            Self::Remind { .. } => "remind",
            Self::Event { .. } => "event",
            Self::Agenda { .. } => "agenda",
            Self::Weather { .. } => "weather",
            Self::Alarms => "alarms",
            Self::Silence { .. } => "silence",
            Self::Fact { .. } => "fact",
            Self::Copy { .. } => "copy",
            Self::Visit { .. } => "visit",
        }
    }

    /// Whether it only tells the owner something.
    pub fn is_question(&self) -> bool {
        matches!(self, Self::Agenda { .. } | Self::Weather { .. } | Self::Alarms | Self::Fact { .. })
    }

    /// Whether nothing is there afterwards that could be there twice.
    pub fn leaves_nothing(&self) -> bool {
        self.is_question() || matches!(self, Self::Visit { .. } | Self::Copy { .. })
    }

    /// Whether this is most likely the same thing, only said in other words: no model names an alarm the same way twice.
    pub fn is_like(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Alarm { at, days, .. }, Self::Alarm { at: other, days: others, .. }) | (Self::Event { at, days, .. }, Self::Event { at: other, days: others, .. }) => at == other && days == others,
            (Self::Remind { text, at, days }, Self::Remind { text: said, at: other, days: others }) => at == other && days == others && (at.is_some() || fold(text) == fold(said)),
            _ => self == other,
        }
    }

    /// The lines that lead to the same on the screen, where one app of the phone always shows it. The model wrote just these after a no.
    pub fn on_screen(&self) -> Option<Vec<String>> {
        let Self::Weather { place, .. } = self else { return None };
        let start = match place.as_ref().map(|place| place.replace(['"', '\\'], "")).filter(|place| !place.trim().is_empty()) {
            None => format!("open \"{WEATHER}\""),
            Some(place) => format!("find \"{WEATHER}\" \"{place}\""),
        };
        Some(vec![start, "look".to_owned()])
    }

    /// For the owner.
    pub fn title(&self) -> String {
        match self {
            Self::Alarm { at, .. } => format!("{} alarmı", at.strftime("%H:%M")),
            Self::Timer { seconds } if seconds % 60 == 0 => format!("{} dakikalık sayaç", seconds / 60),
            Self::Timer { seconds } => format!("{seconds} saniyelik sayaç"),
            Self::Remind { text, .. } => format!("{text} anımsatıcısı"),
            Self::Event { text, .. } => format!("{text} etkinliği"),
            Self::Agenda { .. } => "takvim".into(),
            Self::Weather { .. } => "hava".into(),
            Self::Alarms => "alarmlar".into(),
            Self::Fact { .. } => "telefonun durumu".into(),
            Self::Copy { .. } => "kopyalamak".into(),
            Self::Visit { text, .. } => format!("{text} uygulamasını açmak"),
            Self::Silence { text } => match text.as_str() {
                "alarms" => "bütün alarmları silmek".into(),
                "timers" => "sayacı durdurmak".into(),
                time => format!("{time} alarmını silmek"),
            },
        }
    }
}

/// Whether the owner himself speaks of alarms or timers. A text on the screen must not be able to have one taken away.
pub fn speaks_of_alarms(words: &str) -> bool {
    [" alarm", " sayac", " zamanlayici", " timer", " uyandir"].iter().any(|start| fold(words).contains(start))
}

/// Reads an order from its name and what stands in quotes after it. `Err` tells the model what is wrong with it.
pub fn parse(name: &str, words: &[String], now: DateTime) -> Result<Order, String> {
    let word = |at: usize| words.get(at).filter(|word| !word.trim().is_empty());
    let text = || word(0).cloned().ok_or("write what it is about in quotes".to_owned());
    match name {
        "alarm" => {
            let (at, days) = time(word(0).ok_or("write the time in quotes")?, now)?;
            Ok(Order::Alarm { at, days, text: word(1).cloned().unwrap_or_default() })
        }
        "timer" => match word(0).and_then(|seconds| seconds.trim().parse().ok()) {
            Some(seconds) if seconds > 0 => Ok(Order::Timer { seconds }),
            _ => Err("write the seconds in quotes".into()),
        },
        "remind" => {
            let when = word(1).map(|when| time(when, now)).transpose()?;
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
    let when = schedule::parse(text).ok_or("write the time like \"2026-12-25 08:00\", \"daily 08:00\" or \"mon wed 18:30\"")?;
    let at = when.next(now).ok_or_else(|| format!("that time is over, it is {} now", now.strftime("%Y-%m-%d %H:%M")))?;
    let days = match when {
        When::Once { .. } => Vec::new(),
        When::Weekly { days, .. } => days,
    };
    Ok((at, days))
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
            ("remind", vec!["Süt al"], r#"{"kind":"remind","text":"Süt al","at":null,"days":[]}"#),
            ("remind", vec!["Çöpü çıkar", "tue 20:00"], r#"{"kind":"remind","text":"Çöpü çıkar","at":"2026-12-29T20:00:00","days":[2]}"#),
            ("event", vec!["Dişçi", "2026-12-25 15:00", "2026-12-25 15:30"], r#"{"kind":"event","text":"Dişçi","at":"2026-12-25T15:00:00","end":"2026-12-25T15:30:00","days":[]}"#),
            ("agenda", vec!["2026-12-25"], r#"{"kind":"agenda","day":"2026-12-25"}"#),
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
        let on_screen = |name: &str, words: &[&str]| order(name, words).and_then(|order| order.on_screen());
        assert_eq!(on_screen("weather", &["2026-12-25"]), Some(vec!["open \"Hava Durumu\"".to_owned(), "look".to_owned()]));
        assert_eq!(on_screen("weather", &["2026-12-25", "Oulu"]), Some(vec!["find \"Hava Durumu\" \"Oulu\"".to_owned(), "look".to_owned()]));
        assert_eq!(on_screen("agenda", &[]), None);
        for (name, words) in [("alarm", vec![]), ("alarm", vec!["2026-12-24 07:00"]), ("alarm", vec!["yarın"]), ("timer", vec!["0"]), ("remind", vec!["", "daily 08:00"]), ("event", vec!["Dişçi"]), ("silence", vec!["okul"]), ("silence", vec![])] {
            assert!(sent(name, &words).is_err(), "{name} {words:?}");
        }
    }
}
