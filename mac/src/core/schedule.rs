//! Work for later: "her sabah 8'de hava durumunu söyle".

use jiff::civil::{DateTime, Time, Weekday};
use jiff::{Span, ToSpan};
use serde::{Deserialize, Serialize};

use crate::language::{Both, both};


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

const WEEKDAYS: [Both; 7] = [both("Pzt", "Mon"), both("Sal", "Tue"), both("Çar", "Wed"), both("Per", "Thu"), both("Cum", "Fri"), both("Cmt", "Sat"), both("Paz", "Sun")];
pub const MONTHS: [Both; 12] = [
    both("Ocak", "January"), both("Şubat", "February"), both("Mart", "March"), both("Nisan", "April"), both("Mayıs", "May"), both("Haziran", "June"),
    both("Temmuz", "July"), both("Ağustos", "August"), both("Eylül", "September"), both("Ekim", "October"), both("Kasım", "November"), both("Aralık", "December"),
];

/// The name of a month, from 1 on.
pub fn month(number: i8) -> &'static str {
    MONTHS[usize::from(number.unsigned_abs()) - 1].now()
}

/// The same for the owner.
pub fn for_owner(when: &When) -> String {
    match when {
        When::Once { at } => say!("{} {} {}", "{1} {0}, {2}", at.day(), month(at.month()), at.strftime("%H:%M")),
        When::Weekly { days, at } => {
            let days = match days[..] {
                [1, 2, 3, 4, 5, 6, 7] => say!("Her gün", "Every day"),
                [1, 2, 3, 4, 5] => say!("Hafta içi", "Weekdays"),
                [6, 7] => say!("Hafta sonu", "Weekends"),
                _ => days.iter().filter_map(|day| WEEKDAYS.get(*day as usize - 1).map(|day| day.now())).collect::<Vec<_>>().join(", "),
            };
            format!("{days} {}", at.strftime("%H:%M"))
        }
    }
}

/// Late work is still worth doing for this long, for example after the Mac slept.
const LATEST: i64 = 30;

/// For when this plan is due, if it was not begun yet and is not too late.
pub fn due_since(plan: &Plan, now: DateTime) -> Option<DateTime> {
    plan.when.next(plan.since.max(now.saturating_sub(LATEST.minutes()))).filter(|time| *time <= now)
}

/// From this moment on, a plan that was due then is too late.
pub fn too_late(due: DateTime) -> DateTime {
    due.saturating_add(LATEST.minutes())
}

/// The first plan that has come due and was not begun yet.
pub fn due(plans: &[Plan], now: DateTime) -> Option<Plan> {
    plans.iter().find(|plan| due_since(plan, now).is_some()).cloned()
}

/// The first plan whose time went by without anybody beginning it, and the last such time: after days without this Mac nobody wants to hear of
/// each of them. One that is due just now is still done.
pub fn missed(plans: &[Plan], now: DateTime) -> Option<(Plan, DateTime)> {
    let start = now.saturating_sub(LATEST.minutes());
    let last = |plan: &Plan| std::iter::successors(plan.when.next(plan.since), |time| plan.when.next(*time)).take_while(|time| *time <= start).last();
    plans.iter().filter(|plan| due_since(plan, now).is_none()).find_map(|plan| last(plan).map(|time| (plan.clone(), time)))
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

/// A report that is owed for a plan that came due. It is no plan any more, so it stands on a shelf of its own beside
/// the plans: a daily plan is planned again and owes a report at the same time, and a plan for once is over and must
/// not stand on the page of plans, in what the model is told, or in `due`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Owed {
    pub plan: u32,
    pub task: String,
    /// What the owner said, to know the job this plan became, if it became one.
    #[serde(default)]
    pub words: String,
    /// When it came due.
    pub at: DateTime,
    /// `None` as long as nobody knows what became of it.
    pub result: Option<Said>,
}

/// What the owner is to hear of a plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Said {
    pub text: String,
    pub has_worked: bool,
}

/// A debt for this plan. If the service ends between the debt and `plans.begin`, `due` finds the plan again within
/// its minutes and that debt is replaced, not doubled. An older debt that is still owed, settled or not, stands:
/// each time a plan comes due is owed its own sentence.
pub fn owed(all: &[Owed], plan: &Plan, now: DateTime) -> Vec<Owed> {
    let debt = Owed { plan: plan.id, task: plan.task.clone(), words: plan.words.clone(), at: now, result: None };
    // a number is given again when the plan that had it is over
    let same_try = |debt: &Owed| debt.plan == plan.id && debt.task == plan.task && debt.result.is_none() && debt.at.saturating_add(LATEST.minutes()) >= now;
    all.iter().filter(|debt| !same_try(debt)).cloned().chain([debt]).collect()
}

/// The newest debt of this plan once what became of it is known.
pub fn settled(all: &[Owed], plan: u32, result: Said) -> Vec<Owed> {
    let newest = all.iter().filter(|debt| debt.plan == plan && debt.result.is_none()).map(|debt| debt.at).max();
    all.iter().map(|debt| if debt.plan == plan && Some(debt.at) == newest { Owed { result: Some(result.clone()), ..debt.clone() } } else { debt.clone() }).collect()
}

/// The debts once this one has been told.
pub fn told(all: &[Owed], plan: u32, at: DateTime) -> Vec<Owed> {
    all.iter().filter(|debt| !(debt.plan == plan && debt.at == at)).cloned().collect()
}

/// The debts once the newest of this plan has been told, or has become a job that tells it itself.
pub fn told_latest(all: &[Owed], plan: u32) -> Vec<Owed> {
    match all.iter().filter(|debt| debt.plan == plan).map(|debt| debt.at).max() {
        Some(at) => told(all, plan, at),
        None => all.to_vec(),
    }
}

/// After this long a debt is dropped without a word: nobody wants to hear on Friday of Monday's weather.
const TOO_OLD: i64 = 2;

/// The debts that are still worth telling.
pub fn kept(all: &[Owed], now: DateTime) -> Vec<Owed> {
    all.iter().filter(|debt| debt.at.saturating_add(TOO_OLD.days()) > now).cloned().collect()
}

/// What is to be told now, oldest first. A debt nobody knows the end of is told as begun and not certain, unless its
/// plan still waits to be begun (`since` before the debt): then the plan may yet run and tell its own end.
pub fn to_tell(all: &[Owed], plans: &[Plan], now: DateTime) -> Vec<Owed> {
    let mut debts = kept(all, now);
    // waiting to be begun only counts while `due` would still take it; after its minutes it is begun and not certain
    debts.retain(|debt| debt.result.is_some() || !plans.iter().any(|plan| plan.id == debt.plan && plan.since < debt.at && debt.at.saturating_add(LATEST.minutes()) >= now));
    debts.sort_by_key(|debt| debt.at);
    debts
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
        let turkish = |text: &str| parse(text).map(|when| for_owner(&when)).unwrap_or_default();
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

    #[test]
    fn a_plan_that_nobody_could_begin_is_missed_once() {
        let made = time("2026-12-24T07:00:00");
        let plans = add(&[], parse("2026-12-24 08:00").expect("valid"), "mesaj", "", made);
        let plans = add(&plans, parse("daily 09:00").expect("valid"), "hava", "", made);
        let task = |plans: &[Plan], now: &str| missed(plans, time(now)).map(|(plan, at)| (plan.task, at));
        // as long as it is still done late, it is not missed
        assert_eq!(task(&plans, "2026-12-24T08:29:00"), None);
        assert_eq!(due(&plans, time("2026-12-24T08:29:00")).map(|plan| plan.task).as_deref(), Some("mesaj"));
        assert_eq!(task(&plans, "2026-12-24T08:31:00"), Some(("mesaj".into(), time("2026-12-24T08:00:00"))));
        // one for once is gone afterwards, a daily one waits for its next time
        let plans = begun(&plans, 1, time("2026-12-24T08:31:00"));
        assert_eq!(plans.len(), 1);
        assert_eq!(task(&plans, "2026-12-24T08:31:00"), None);
        // yesterday's was missed, but today's can still be done and must not go with it
        assert_eq!(task(&plans, "2026-12-25T09:10:00"), None);
        assert_eq!(task(&plans, "2026-12-25T10:00:00"), Some(("hava".into(), time("2026-12-25T09:00:00"))));
        // after days without this Mac it is today's that he hears of, and not one that is too old to be told
        assert_eq!(task(&plans, "2026-12-29T10:00:00"), Some(("hava".into(), time("2026-12-29T09:00:00"))));
        let plans = begun(&plans, 2, time("2026-12-25T10:00:00"));
        assert_eq!(task(&plans, "2026-12-25T10:00:00"), None);
        assert_eq!(due(&plans, time("2026-12-26T09:00:00")).map(|plan| plan.task).as_deref(), Some("hava"));
    }

    #[test]
    fn a_plan_that_came_due_owes_exactly_one_sentence() {
        let made = time("2026-12-24T07:00:00");
        let plans = add(&[], parse("daily 08:00").expect("valid"), "hava", "", made);
        let plan = due(&plans, time("2026-12-24T08:00:00")).expect("due");
        // the debt stands before the plan is begun, and a second try replaces it instead of doubling it
        let debts = owed(&[], &plan, time("2026-12-24T08:00:00"));
        let debts = owed(&debts, &plan, time("2026-12-24T08:01:00"));
        assert_eq!(debts.len(), 1);
        // while the plan still waits to be begun, nothing is told: it may yet run
        assert!(to_tell(&debts, &plans, time("2026-12-24T08:02:00")).is_empty());
        // begun and then cut off, by an error or the end of the service: begun, and not certain
        let plans = begun(&plans, plan.id, time("2026-12-24T08:01:00"));
        let tell = to_tell(&debts, &plans, time("2026-12-24T08:02:00"));
        assert_eq!(tell.len(), 1);
        assert_eq!(tell[0].result, None);
        // known at last, and told: nothing is owed any more
        let debts = settled(&debts, plan.id, Said { text: "Güneşli.".into(), has_worked: true });
        assert_eq!(to_tell(&debts, &plans, time("2026-12-24T08:03:00"))[0].result.as_ref().map(|said| said.text.as_str()), Some("Güneşli."));
        assert!(told_latest(&debts, plan.id).is_empty());
        // two days after its time a debt is dropped without a word, settled or not
        assert!(kept(&debts, time("2026-12-26T08:02:00")).is_empty());
        assert!(to_tell(&debts, &plans, time("2026-12-26T08:02:00")).is_empty());
        assert_eq!(kept(&debts, time("2026-12-26T08:00:00")).len(), 1);
        // the next day owes its own sentence and does not take yesterday's away
        let debts = owed(&debts, &plan, time("2026-12-25T08:00:00"));
        assert_eq!(debts.len(), 2);
        assert_eq!(to_tell(&debts, &plans, time("2026-12-25T08:01:00")).len(), 1, "today's may still run");
        let plans = begun(&plans, plan.id, time("2026-12-25T08:00:00"));
        assert_eq!(to_tell(&debts, &plans, time("2026-12-25T08:01:00")).len(), 2);
        // another plan that was given the same number does not take the debt of the first away
        let other = Plan { task: "ilaç".into(), ..plan.clone() };
        assert_eq!(owed(&owed(&[], &plan, time("2026-12-24T08:00:00")), &other, time("2026-12-24T08:10:00")).len(), 2);
        // a debt whose plan was never begun and whose minutes are over is told as not certain, not dropped
        let waiting = owed(&[], &plan, time("2026-12-24T08:00:00"));
        let unbegun = add(&[], parse("daily 08:00").expect("valid"), "hava", "", made);
        assert!(to_tell(&waiting, &unbegun, time("2026-12-24T08:20:00")).is_empty());
        assert_eq!(to_tell(&waiting, &unbegun, time("2026-12-24T09:00:00")).len(), 1);
    }
}
