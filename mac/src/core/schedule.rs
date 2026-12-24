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

/// Late work is still worth doing for this long, for example after the Mac slept.
const LATEST: i64 = 30;

/// What has come due since `last_check`.
pub fn due(plans: &[Plan], last_check: DateTime, now: DateTime) -> Vec<Plan> {
    let from = last_check.max(now.saturating_sub(LATEST.minutes()));
    plans.iter().filter(|plan| plan.when.next(from).is_some_and(|time| time <= now)).cloned().collect()
}

/// Without the plans that will never come due again.
pub fn remaining(plans: Vec<Plan>, now: DateTime) -> Vec<Plan> {
    plans.into_iter().filter(|plan| plan.when.next(now).is_some()).collect()
}

pub fn add(plans: &[Plan], when: When, task: &str, words: &str) -> Vec<Plan> {
    let id = plans.iter().map(|plan| plan.id).max().unwrap_or(0) + 1;
    let plan = Plan { id, when, task: task.to_owned(), words: words.to_owned() };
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
        for text in ["tomorrow 08:00", "daily", "08:00", "daily 25:00", "someday 08:00"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn work_comes_due_once() {
        // a Thursday
        let plans = add(&add(&[], parse("weekdays 08:00").expect("valid"), "hava", ""), parse("2026-12-24 08:05").expect("valid"), "mesaj", "");
        let tasks = |from: &str, to: &str| due(&plans, time(from), time(to)).iter().map(|plan| plan.task.clone()).collect::<Vec<_>>();
        assert_eq!(tasks("2026-12-24T07:59:55", "2026-12-24T08:00:00"), ["hava"]);
        assert_eq!(tasks("2026-12-24T08:00:00", "2026-12-24T08:00:05"), [""; 0]);
        assert_eq!(tasks("2026-12-24T07:00:00", "2026-12-24T08:20:00"), ["hava", "mesaj"]);
        assert_eq!(tasks("2026-12-24T07:00:00", "2026-12-24T12:00:00"), [""; 0]);
        assert_eq!(tasks("2026-12-26T07:59:00", "2026-12-26T08:01:00"), [""; 0]);
        assert_eq!(remaining(plans, time("2026-12-24T09:00:00")).len(), 1);
    }
}
