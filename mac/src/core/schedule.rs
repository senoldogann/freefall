//! Work for later: "her sabah 8'de hava durumunu söyle", "eve varınca kediyi hatırlat".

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
    /// The last change to its schedule or run. Only times after this count.
    pub since: DateTime,
    /// When the owner last arrived or left, for a plan of a place. Only the app on his phone knows that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reached: Option<DateTime>,
    #[serde(default)]
    pub is_paused: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<Last>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub running: Option<Run>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Last {
    pub at: DateTime,
    #[serde(flatten)]
    pub said: Said,
}

/// Kept until the result is known, even if it is a job that waits for the owner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub job: String,
    pub at: DateTime,
}

/// The row he touched. The number can be given again, and the same plan may have run since.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanKey {
    pub id: u32,
    pub task: String,
    pub since: DateTime,
}

impl PlanKey {
    pub fn matches(&self, plan: &Plan) -> bool {
        self.id == plan.id && self.task == plan.task && self.since == plan.since
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanLine {
    #[serde(flatten)]
    pub key: PlanKey,
    pub when: String,
    #[serde(flatten)]
    pub kind: Kind,
    pub is_paused: bool,
    pub is_running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<DateTime>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<Last>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watch: Option<Watch>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Kind {
    Once,
    Weekly { days: Vec<i8> },
    Place { is_every: bool },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum When {
    Once { at: DateTime },
    /// On these days of the week, 1 is Monday.
    Weekly { days: Vec<i8>, at: Time },
    /// When he arrives at a place or leaves it. Where that is only his phone knows; here it is a name such as "home".
    Place { place: String, edge: Edge, is_every: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Edge {
    Arrive,
    Leave,
}

impl Edge {
    fn word(self) -> &'static str {
        match self {
            Self::Arrive => "arrive",
            Self::Leave => "leave",
        }
    }
}

/// What the app on the phone has to watch for a plan of a place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Watch {
    pub place: String,
    pub edge: Edge,
}

/// A name is a few words and no sentence.
const LONGEST_PLACE: usize = 30;

fn place(text: &str) -> Option<When> {
    let (is_every, text) = text.strip_prefix("every ").map_or((false, text), |rest| (true, rest));
    let (word, place) = text.split_once(' ')?;
    let edge = [Edge::Arrive, Edge::Leave].into_iter().find(|edge| edge.word() == word)?;
    let place = place.split_whitespace().collect::<Vec<_>>().join(" ");
    (!place.is_empty() && place.chars().count() <= LONGEST_PLACE).then_some(When::Place { place, edge, is_every })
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

/// Reads "2026-12-25 08:00", "daily 08:00", "weekdays 08:00", "weekends 10:00", "mon wed fri 18:30", "arrive home" or "every leave work".
pub fn parse(text: &str) -> Option<When> {
    let text = text.trim().to_lowercase();
    if let Some(when) = place(&text) {
        return Some(when);
    }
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
    pub fn watch(&self) -> Option<Watch> {
        match self {
            Self::Place { place, edge, .. } => Some(Watch { place: place.clone(), edge: *edge }),
            _ => None,
        }
    }

    /// The next time after `moment`, if the clock alone can tell.
    pub fn next(&self, moment: DateTime) -> Option<DateTime> {
        match self {
            Self::Once { at } => (*at > moment).then_some(*at),
            Self::Weekly { days, at } => (0..=7)
                .filter_map(|ahead| moment.date().checked_add(Span::new().days(ahead)).ok())
                .filter(|date| days.contains(&date.weekday().to_monday_one_offset()))
                .map(|date| date.to_datetime(*at))
                .find(|time| *time > moment),
            Self::Place { .. } => None,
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
            Self::Place { place, edge, is_every } => format!("{}{} {place}", if *is_every { "every " } else { "" }, edge.word()),
        }
    }
}

impl Plan {
    pub fn key(&self) -> PlanKey {
        PlanKey { id: self.id, task: self.task.clone(), since: self.since }
    }

    pub fn line(&self, now: DateTime) -> PlanLine {
        let kind = match &self.when {
            When::Once { .. } => Kind::Once,
            When::Weekly { days, .. } => Kind::Weekly { days: days.clone() },
            When::Place { is_every, .. } => Kind::Place { is_every: *is_every },
        };
        let watch = if self.is_paused { None } else { self.when.watch() };
        PlanLine { key: self.key(), when: for_owner(&self.when), kind, is_paused: self.is_paused, is_running: self.running.is_some(), next: self.next_clock(now), last: self.last.clone(), watch }
    }

    pub fn next_clock(&self, now: DateTime) -> Option<DateTime> {
        if self.is_paused { None } else { self.when.next(now.max(self.since)) }
    }

    /// Whether he can have it done now.
    pub fn can_start(&self) -> bool {
        !self.is_paused && self.running.is_none()
    }

    /// Nothing that comes before this is done. A run covers what comes right after it, but one that waits for him since yesterday, as for a sign-in, makes way for today's.
    fn is_covered_until(&self) -> DateTime {
        self.running.as_ref().map_or(self.since, |run| self.since.max(too_late(run.at)))
    }

    /// The next time after `moment` at which it comes due. A plan of a place does when he has arrived or left, and only the once.
    fn next(&self, moment: DateTime) -> Option<DateTime> {
        if self.is_paused {
            return None;
        }
        let moment = moment.max(self.is_covered_until());
        match self.when {
            When::Place { .. } => self.reached.filter(|reached| *reached > moment),
            _ => self.when.next(moment),
        }
    }

    /// Whether it stays once it has begun.
    fn goes_on(&self) -> bool {
        match self.when {
            When::Place { is_every, .. } => is_every,
            When::Once { .. } => false,
            When::Weekly { .. } => true,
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
        When::Place { place, edge, is_every } => at_place(place, *edge, *is_every),
    }
}

/// "Eve varınca", "Every time you leave work".
fn at_place(place: &str, edge: Edge, is_every: bool) -> String {
    let turkish = match (place, edge) {
        ("home", Edge::Arrive) => "Eve".to_owned(),
        ("home", Edge::Leave) => "Evden".to_owned(),
        ("work", Edge::Arrive) => "İşe".to_owned(),
        ("work", Edge::Leave) => "İşten".to_owned(),
        _ => format!("{place}:"),
    };
    let (once, every) = match edge {
        Edge::Arrive => ("varınca", "her varışta"),
        Edge::Leave => ("çıkınca", "her çıkışta"),
    };
    let english = match (place, edge) {
        ("home", Edge::Arrive) => "you get home".to_owned(),
        (_, Edge::Arrive) => format!("you get to {place}"),
        (_, Edge::Leave) => format!("you leave {place}"),
    };
    if is_every {
        say!("{turkish} {every}", "Every time {english}")
    } else {
        say!("{turkish} {once}", "When {english}")
    }
}

/// Late work is still worth doing for this long, for example after the Mac slept.
const LATEST: i64 = 30;

/// For when this plan is due, if it was not begun yet and is not too late.
pub fn due_since(plan: &Plan, now: DateTime) -> Option<DateTime> {
    plan.next(plan.since.max(now.saturating_sub(LATEST.minutes()))).filter(|time| *time <= now)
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
    let last = |plan: &Plan| std::iter::successors(plan.next(plan.since), |time| plan.next(*time)).take_while(|time| *time <= start).last();
    plans.iter().filter(|plan| due_since(plan, now).is_none()).find_map(|plan| last(plan).map(|time| (plan.clone(), time)))
}

/// The plans once this one has begun. Those that will never come due again are gone.
pub fn begun(plans: &[Plan], id: u32, now: DateTime) -> Vec<Plan> {
    let marked = plans.iter().map(|plan| if plan.id == id { Plan { since: now, ..plan.clone() } } else { plan.clone() });
    marked.filter(|plan| plan.id != id || plan.goes_on()).collect()
}

/// The app may tell of one arrival again, and a Mac reckons its time from how long ago that was. So shortly after a plan was made or begun nothing counts.
const SAME_ARRIVAL: i64 = 1;

/// The plans once he has arrived at this place or left it. What was planned or begun after that does not count it.
pub fn reached(plans: &[Plan], place: &str, edge: Edge, at: DateTime) -> Vec<Plan> {
    let is_meant = |plan: &Plan| !plan.is_paused && at > plan.is_covered_until() && matches!(&plan.when, When::Place { place: name, edge: way, .. } if name == place && *way == edge) && at > plan.since.saturating_add(SAME_ARRIVAL.minutes());
    plans.iter().map(|plan| if is_meant(plan) { Plan { reached: Some(at), ..plan.clone() } } else { plan.clone() }).collect()
}

/// Plans of places are numbered from here on. A version from before them numbers its own without seeing these.
const FIRST_OF_PLACES: u32 = 1000;

pub fn add(plans: &[Plan], when: When, task: &str, words: &str, now: DateTime) -> Vec<Plan> {
    let is_of_place = |when: &When| matches!(when, When::Place { .. });
    let kind = is_of_place(&when);
    let floor = if kind { FIRST_OF_PLACES } else { 0 };
    let id = plans.iter().filter(|plan| is_of_place(&plan.when) == kind).map(|plan| plan.id).fold(floor, u32::max) + 1;
    let plan = Plan { id, when, task: task.to_owned(), words: words.to_owned(), since: now, reached: None, is_paused: false, last: None, running: None };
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<String>,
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
    let debt = Owed { plan: plan.id, task: plan.task.clone(), words: plan.words.clone(), at: now, result: None, job: None };
    // a number is given again when the plan that had it is over
    let same_try = |debt: &Owed| debt.plan == plan.id && debt.task == plan.task && debt.at > plan.since && (debt.at == now || debt.result.is_none() && debt.at.saturating_add(LATEST.minutes()) >= now);
    all.iter().filter(|debt| !same_try(debt)).cloned().chain([debt]).collect()
}

/// The debts once this one has been told.
pub fn told(all: &[Owed], plan: u32, at: DateTime) -> Vec<Owed> {
    all.iter().filter(|debt| !(debt.plan == plan && debt.at == at)).cloned().collect()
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
    debts.retain(|debt| debt.result.is_some() || !plans.iter().any(|plan| plan.id == debt.plan && plan.task == debt.task && plan.since < debt.at && debt.at.saturating_add(LATEST.minutes()) >= now));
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

    /// Yesterday's may wait for him, as for a sign-in. Today's is done all the same.
    #[test]
    fn a_run_covers_only_what_comes_right_after_it() {
        let since = time("2026-12-24T07:50:00");
        let running = |when: &str| {
            let plan = add(&[], parse(when).expect("valid"), "hava", "", since).remove(0);
            [Plan { running: Some(Run { job: "first".into(), at: since }), ..plan }]
        };
        let daily = running("daily 08:00");
        for (now, is_due) in [("2026-12-24T08:01:00", false), ("2026-12-25T08:01:00", true)] {
            assert_eq!(due(&daily, time(now)).is_some(), is_due, "{now}");
        }
        assert_eq!(missed(&daily, time("2026-12-24T09:00:00")), None);
        assert_eq!(missed(&daily, time("2026-12-25T09:00:00")).map(|(_, at)| at), Some(time("2026-12-25T08:00:00")));
        let home = running("every arrive home");
        for (at, is_due) in [("2026-12-24T08:10:00", false), ("2026-12-24T18:00:00", true)] {
            assert_eq!(due(&reached(&home, "home", Edge::Arrive, time(at)), time(at)).is_some(), is_due, "{at}");
        }
    }

    #[test]
    fn a_plan_of_a_place_is_read_and_said_the_same_way() {
        for text in ["arrive home", "leave work", "every arrive home", "every leave the gym"] {
            assert_eq!(parse(text).map(|when| when.describe()).as_deref(), Some(text));
        }
        assert_eq!(parse("Arrive   Home"), parse("arrive home"));
        for text in ["arrive", "leave ", "every arrive", "arrive a name that is far too long to be a place"] {
            assert_eq!(parse(text), None, "{text}");
        }
        let owner = |text: &str| parse(text).map(|when| for_owner(&when)).unwrap_or_default();
        assert_eq!(owner("arrive home"), "Eve varınca");
        assert_eq!(owner("every leave work"), "İşten her çıkışta");
        assert_eq!(owner("leave gym"), "gym: çıkınca");
        crate::language::Language::English.within(|| {
            assert_eq!(owner("arrive home"), "When you get home");
            assert_eq!(owner("every leave work"), "Every time you leave work");
        });
    }

    #[test]
    fn a_plan_of_a_place_comes_due_once_for_one_arrival() {
        let made = time("2026-12-24T07:00:00");
        let plans = add(&[], parse("daily 08:00").expect("valid"), "hava", "", made);
        let plans = add(&plans, parse("arrive home").expect("valid"), "kedi", "", made);
        let plans = add(&plans, parse("every leave home").expect("valid"), "ışık", "", made);
        assert_eq!(plans.iter().map(|plan| plan.id).collect::<Vec<_>>(), [1, 1001, 1002]);
        let task = |plans: &[Plan], now: &str| due(plans, time(now)).map(|plan| plan.task);
        // no time of the clock makes it due, and nothing is missed
        assert_eq!(task(&plans, "2026-12-24T07:30:00"), None);
        assert_eq!(missed(&plans[1..], time("2026-12-28T10:00:00")), None);
        // another place, another way and a time before the plan was made do not count
        let elsewhere = reached(&plans, "work", Edge::Arrive, time("2026-12-24T07:20:00"));
        let before = reached(&elsewhere, "home", Edge::Arrive, made);
        assert_eq!(before, plans);
        let home = reached(&plans, "home", Edge::Arrive, time("2026-12-24T07:20:00"));
        assert_eq!(task(&home, "2026-12-24T07:20:00").as_deref(), Some("kedi"));
        // one for a single time is over once begun, and told twice of one arrival changes nothing
        let after = begun(&home, 1001, time("2026-12-24T07:20:01"));
        assert_eq!(after.iter().map(|plan| plan.id).collect::<Vec<_>>(), [1, 1002]);
        // one for every time stays, and waits for the next leaving
        let left = reached(&after, "home", Edge::Leave, time("2026-12-24T07:40:00"));
        assert_eq!(task(&left, "2026-12-24T07:40:00").as_deref(), Some("ışık"));
        let after = begun(&left, 1002, time("2026-12-24T07:40:00"));
        assert_eq!(after.len(), 2);
        let again = reached(&after, "home", Edge::Leave, time("2026-12-24T07:40:00"));
        assert_eq!(task(&again, "2026-12-24T07:41:00"), None);
        // told too late, it is missed like a time
        let late = reached(&plans, "home", Edge::Arrive, time("2026-12-24T07:20:00"));
        assert_eq!(due_since(&late[1], time("2026-12-24T08:00:00")), None);
        assert_eq!(missed(&late[1..2], time("2026-12-24T08:00:00")).map(|(plan, at)| (plan.id, at)), Some((1001, time("2026-12-24T07:20:00"))));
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
        let mut debts = debts;
        debts[0].result = Some(Said { text: "Güneşli.".into(), has_worked: true });
        assert_eq!(to_tell(&debts, &plans, time("2026-12-24T08:03:00"))[0].result.as_ref().map(|said| said.text.as_str()), Some("Güneşli."));
        assert!(told(&debts, plan.id, debts[0].at).is_empty());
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
