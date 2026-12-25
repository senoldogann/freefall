//! Work for later: "her sabah 8'de hava durumunu söyle".

use jiff::civil::{DateTime, Time, Weekday};
use jiff::{Span, ToSpan};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub id: u32,
    pub when: When,
    /// What to do, as the model put it.
    pub task: String,
    /// What the owner said when it was planned. Only this decides about steps that cannot be undone.
    pub words: String,
    /// When it was planned or last begun, whichever is later. It never comes due twice for the same time.
    pub since: DateTime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum When {
    Once { at: DateTime },
    /// On these days of the week, 1 is Monday.
    Weekly { days: Vec<i8>, at: Time },
}

const DAYS: [(&str, Weekday); 7] = [
    ("mon", Weekday::Monday),
    ("tue", Weekday::Tuesday),
    ("wed", Weekday::Wednesday),
    ("thu", Weekday::Thursday),
    ("fri", Weekday::Friday),
    ("sat", Weekday::Saturday),
    ("sun", Weekday::Sunday),
];

/// Reads "2026-12-25 08:00", "daily 08:00", "weekdays 08:00", "weekends 10:00" or "mon wed fri 18:30".
pub fn parse(text: &str) -> Option<When> {
    let text = text.trim().to_lowercase();
    let (day, time) = text.rsplit_once(' ')?;
    let at: Time = time.parse().ok()?;
    if let Ok(date) = day.trim().parse::<jiff::civil::Date>() {
        return Some(When::Once { at: date.to_datetime(at) });
    }
    let days = match day.trim() {
        "daily" | "every day" => (1..=7).collect(),
        "weekdays" => (1..=5).collect(),
        "weekends" => vec![6, 7],
        named => {
            let named = named.split([',', ' ']).filter(|day| !day.is_empty());
            named.map(|day| DAYS.iter().find(|(name, _)| day.starts_with(name)).map(|(_, day)| day.to_monday_one_offset())).collect::<Option<Vec<_>>>()?
        }
    };
    (!days.is_empty()).then_some(When::Weekly { days, at })
}

impl When {
    /// The next time after `moment`, if there is one.
    pub fn next(&self, moment: DateTime) -> Option<DateTime> {
        match self {
            Self::Once { at } => (*at > moment).then_some(*at),
            Self::Weekly { days, at } => (0..=7)
                .filter_map(|ahead| moment.date().checked_add(Span::new().days(ahead)).ok())
                .filter(|date| days.contains(&date.weekday().to_monday_one_offset()))
                .map(|date| date.to_datetime(*at))
                .find(|time| *time > moment),
        }
    }

    /// For the owner and the model alike.
    pub fn describe(&self) -> String {
        match self {
            Self::Once { at } => at.strftime("%Y-%m-%d %H:%M").to_string(),
            Self::Weekly { days, at } => {
                let named = |day: &i8| DAYS.iter().find(|(_, weekday)| weekday.to_monday_one_offset() == *day).map_or("", |(name, _)| *name);
                let days = match days[..] {
                    [1, 2, 3, 4, 5, 6, 7] => "daily".to_owned(),
                    [1, 2, 3, 4, 5] => "weekdays".to_owned(),
                    [6, 7] => "weekends".to_owned(),
                    _ => days.iter().map(named).collect::<Vec<_>>().join(" "),
                };
                format!("{days} {}", at.strftime("%H:%M"))
            }
        }
    }
}

const TURKISH_DAYS: [&str; 7] = ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"];
pub const TURKISH_MONTHS: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];

/// The same for the owner.
pub fn in_turkish(when: &When) -> String {
    match when {
        When::Once { at } => format!("{} {} {}", at.day(), TURKISH_MONTHS[at.month() as usize - 1], at.strftime("%H:%M")),
        When::Weekly { days, at } => {
            let days = match days[..] {
                [1, 2, 3, 4, 5, 6, 7] => "Her gün".to_owned(),
                [1, 2, 3, 4, 5] => "Hafta içi".to_owned(),
                [6, 7] => "Hafta sonu".to_owned(),
                _ => days.iter().filter_map(|day| TURKISH_DAYS.get(*day as usize - 1).copied()).collect::<Vec<_>>().join(", "),
            };
            format!("{days} {}", at.strftime("%H:%M"))
        }
    }
}

/// Late work is still worth doing for this long, for example after the Mac slept.
const LATEST: i64 = 30;

/// The first plan that has come due and was not begun yet.
pub fn due(plans: &[Plan], now: DateTime) -> Option<Plan> {
    let from = |plan: &Plan| plan.since.max(now.saturating_sub(LATEST.minutes()));
    plans.iter().find(|plan| plan.when.next(from(plan)).is_some_and(|time| time <= now)).cloned()
}

/// The plans once this one has begun. Those that will never come due again are gone.
pub fn begun(plans: &[Plan], id: u32, now: DateTime) -> Vec<Plan> {
    let marked = plans.iter().map(|plan| if plan.id == id { Plan { since: now, ..plan.clone() } } else { plan.clone() });
    marked.filter(|plan| plan.id != id || plan.when.next(now).is_some()).collect()
}

pub fn add(plans: &[Plan], when: When, task: &str, words: &str, now: DateTime) -> Vec<Plan> {
    let id = plans.iter().map(|plan| plan.id).max().unwrap_or(0) + 1;
    let plan = Plan { id, when, task: task.to_owned(), words: words.to_owned(), since: now };
    plans.iter().cloned().chain([plan]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn time(text: &str) -> DateTime {
        text.parse().expect("a time")
    }

    #[test]
    fn times_are_read_and_said_the_same_way() {
        for text in ["2026-12-25 08:00", "daily 08:00", "weekdays 07:30", "weekends 10:00", "mon wed fri 18:30"] {
            assert_eq!(parse(text).map(|when| when.describe()).as_deref(), Some(text));
        }
        let turkish = |text: &str| parse(text).map(|when| in_turkish(&when)).unwrap_or_default();
        assert_eq!(turkish("2026-12-25 08:00"), "25 Aralık 08:00");
        assert_eq!(turkish("mon wed fri 18:30"), "Pzt, Çar, Cum 18:30");
        for text in ["tomorrow 08:00", "daily", "08:00", "daily 25:00", "someday 08:00"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn work_comes_due_once() {
        // a Thursday morning
        let made = time("2026-12-24T07:00:00");
        let plans = add(&[], parse("weekdays 08:00").expect("valid"), "hava", "", made);
        let plans = add(&plans, parse("2026-12-24 08:05").expect("valid"), "mesaj", "", made);
        let task = |plans: &[Plan], now: &str| due(plans, time(now)).map(|plan| plan.task);
        assert_eq!(task(&plans, "2026-12-24T07:59:55"), None);
        assert_eq!(task(&plans, "2026-12-24T08:00:00").as_deref(), Some("hava"));
        // begun is begun, even if the phone goes away in the middle of it
        let plans = begun(&plans, 1, time("2026-12-24T08:00:00"));
        assert_eq!(task(&plans, "2026-12-24T08:00:20"), None);
        assert_eq!(task(&plans, "2026-12-24T08:20:00").as_deref(), Some("mesaj"));
        assert_eq!(task(&plans, "2026-12-24T12:00:00"), None);
        // once is over, weekdays go on after the weekend
        let plans = begun(&plans, 2, time("2026-12-24T08:20:00"));
        assert_eq!(plans.len(), 1);
        assert_eq!(task(&plans, "2026-12-25T08:01:00").as_deref(), Some("hava"));
        let plans = begun(&plans, 1, time("2026-12-25T08:01:00"));
        assert_eq!(task(&plans, "2026-12-26T08:01:00"), None);
        assert_eq!(task(&plans, "2026-12-28T08:01:00").as_deref(), Some("hava"));
    }
}
