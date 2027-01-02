//! What is planned on a phone that works alone. Nothing of ours runs at a set time there, so iOS says that a time has come and the owner starts the plan. It is begun on the
//! disk before it is done, so whatever ends the app then, it is not done twice.

use std::path::Path;

use jiff::civil::{Date, DateTime, Time};
use serde::{Deserialize, Serialize};

use super::desk::Papers;
use crate::core::schedule::{self, Edge, Plan, PlanKey, PlanLine, Said, When};
use crate::language::{Both, both};
use crate::seal::Seal;
use crate::store::{Debts, Plans, StoreError};

/// A time of a plan as it stands before him. A number alone is given again when the plan that had it is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Occurrence {
    pub plan: u32,
    pub at: DateTime,
}

/// A notification from before, or the row he wants done now.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Selection {
    Due { plan: u32, at: DateTime, task: Option<String> },
    Now(PlanKey),
}

/// What a plan asks for once he has started it.
#[derive(Debug, Clone, PartialEq)]
pub struct Started {
    /// As the model put it. This is what is to be done.
    pub task: String,
    /// What he said when he planned it. Only this decides about steps that cannot be undone.
    pub words: String,
}

/// When iOS has to say something, as it takes it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Slot {
    Once { date: Date, hour: i8, minute: i8 },
    Daily { hour: i8, minute: i8 },
    /// 1 is Monday.
    Weekly { day: i8, hour: i8, minute: i8 },
}

/// The page "Planlananlar" as the app draws it.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Page {
    pub plans: Vec<Row>,
    pub due: Vec<Due>,
    pub troubles: Vec<Trouble>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub line: PlanLine,
    pub slots: Vec<Slot>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Due {
    #[serde(flatten)]
    pub occurrence: Occurrence,
    /// From then on it is too late.
    pub until: DateTime,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Trouble {
    #[serde(flatten)]
    pub occurrence: Occurrence,
    pub task: String,
    /// It was begun, and nobody knows what came of it. Otherwise nobody started it.
    pub is_uncertain: bool,
}

const MISSED: Both = both("Zamanında başlatmadın, o sefer yapılmadı.", "You didn't start it in time, so it wasn't done.");

pub struct Diary {
    pub plans: Plans,
    /// What he has to hear of a time of a plan: from before it is begun until it has ended before his eyes.
    debts: Debts,
}

impl Diary {
    /// In the folder of the book.
    pub fn load_from(folder: &Path, seal: &Seal) -> Result<Self, StoreError> {
        Ok(Self { plans: Plans::load_from(folder, seal)?, debts: Debts::at(folder, seal)? })
    }

    /// Writes down what nobody started in its time, once, and forgets what is too old to tell.
    pub fn own_up(&mut self, now: DateTime) -> Result<(), StoreError> {
        while let Some((plan, at)) = schedule::missed(self.plans.all(), now) {
            let missed = crate::store::Start::Missed(Said { text: MISSED.into(), has_worked: false });
            self.plans.begin(&plan, now, at, missed, &mut self.debts)?;
        }
        self.debts.keep(now)
    }

    pub fn page(&self, now: DateTime, papers: &Papers) -> Page {
        let row = |plan: &Plan| Row { line: plan.line(now), slots: if plan.is_paused { Vec::new() } else { slots(&plan.when) } };
        let due = |plan: &Plan| schedule::due_since(plan, now).map(|at| Due { occurrence: Occurrence { plan: plan.id, at }, until: schedule::too_late(at) });
        // Refreshing the page in the middle of an order must not announce an interruption.
        let at_work = |debt: &schedule::Owed| debt.job.as_ref().is_some_and(|job| papers.is_at(job) || papers.stands(job));
        let trouble = |debt: &schedule::Owed| Trouble { occurrence: Occurrence { plan: debt.plan, at: debt.at }, task: debt.task.clone(), is_uncertain: debt.result.is_none() };
        Page {
            plans: self.plans.all().iter().map(row).collect(),
            due: self.plans.all().iter().filter_map(due).collect(),
            troubles: schedule::to_tell(self.debts.all(), self.plans.all(), now).iter().filter(|debt| !at_work(debt)).map(trouble).collect(),
        }
    }

    /// He has arrived at this place or left it. What is planned for that is due from then on, like what has a time.
    pub fn reached(&mut self, place: &str, edge: Edge, at: DateTime) -> Result<(), StoreError> {
        self.plans.reach(place, edge, at)
    }

    fn selected(&self, selection: &Selection, now: DateTime) -> Option<&Plan> {
        self.plans.all().iter().find(|row| match selection {
            Selection::Due { plan, at, task } => row.id == *plan && task.as_ref().is_none_or(|task| *task == row.task) && schedule::due_since(row, now) == Some(*at),
            Selection::Now(key) => key.matches(row) && row.can_start(),
        })
    }

    /// What it would ask for, to see first whether anybody can do that. Nothing is begun by it.
    pub fn look_up(&self, selection: &Selection, now: DateTime) -> Option<Started> {
        self.selected(selection, now).map(|plan| Started { task: plan.task.clone(), words: plan.words.clone() })
    }

    pub fn start_run(&mut self, selection: &Selection, job: &str, now: DateTime) -> Result<Option<Started>, StoreError> {
        let Some(plan) = self.selected(selection, now).cloned() else { return Ok(None) };
        let at = schedule::due_since(&plan, now).unwrap_or(now);
        let is_begun = self.plans.begin(&plan, now, at, crate::store::Start::Run(job), &mut self.debts)?;
        Ok(is_begun.then_some(Started { task: plan.task, words: plan.words }))
    }

    /// He has seen how it ended, or the job has its own card and tells him itself.
    pub fn ended(&mut self, job: &str, result: Option<Said>, now: DateTime) -> Result<(), StoreError> {
        if let Some(said) = result {
            self.plans.finish(job, said, now)?;
        }
        self.debts.tell_job(job)
    }

    /// A job can finish in another request. Leave the ones still at work alone, including any without a job yet.
    pub fn recover(&mut self, papers: &Papers, now: DateTime) -> Result<(), StoreError> {
        let runs: Vec<_> = self.plans.all().iter().filter_map(|plan| plan.running.clone()).collect();
        for run in runs {
            if papers.is_at(&run.job) || papers.stands(&run.job) {
                continue;
            }
            let end = papers.resting().find(|job| job.id == run.job).and_then(|job| job.end.as_ref());
            if let Some(end) = end {
                self.ended(&run.job, Some(Said { text: end.text.clone(), has_worked: end.has_worked }), now)?;
            } else {
                self.plans.finish(&run.job, Said::uncertain(), now)?;
            }
        }
        Ok(())
    }

    /// Returns whether there was such a plan.
    pub fn remove(&mut self, plan: u32) -> Result<bool, StoreError> {
        self.plans.remove(plan)
    }
}

fn slots(when: &When) -> Vec<Slot> {
    let of = |at: &Time| (at.hour(), at.minute());
    match when {
        When::Place { .. } => Vec::new(),
        When::Once { at } => vec![Slot::Once { date: at.date(), hour: at.hour(), minute: at.minute() }],
        When::Weekly { days, at } if days.len() == 7 => {
            let (hour, minute) = of(at);
            vec![Slot::Daily { hour, minute }]
        }
        When::Weekly { days, at } => {
            let (hour, minute) = of(at);
            days.iter().map(|day| Slot::Weekly { day: *day, hour, minute }).collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::tests::Folder;

    impl Diary {
        fn start(&mut self, occurrence: Occurrence, now: DateTime) -> Result<Option<Started>, StoreError> {
            self.start_run(&Selection::Due { plan: occurrence.plan, at: occurrence.at, task: None }, "test", now)
        }
    }

    const WORDS: &str = "her sabah sekizde hava durumunu söyle";

    fn seal() -> Seal {
        Seal::new(&[7; 32])
    }

    fn at(text: &str) -> DateTime {
        text.parse().expect("a time")
    }

    fn diary(folder: &Folder) -> Diary {
        Diary::load_from(&folder.0, &seal()).expect("opened")
    }

    /// Planned on Monday the 28th at noon.
    fn planned(folder: &Folder, when: &str) -> Diary {
        let mut diary = diary(folder);
        diary.plans.add(schedule::parse(when).expect("a plan"), "Hava durumunu söyle", WORDS, at("2026-12-28 12:00")).expect("written");
        diary
    }

    fn due(diary: &Diary, now: &str) -> Vec<Occurrence> {
        diary.page(at(now), &Default::default()).due.iter().map(|due| due.occurrence).collect()
    }

    const TUESDAY: &str = "2026-12-29 08:00";

    fn tuesday() -> Occurrence {
        Occurrence { plan: 1, at: at(TUESDAY) }
    }

    #[test]
    fn it_can_be_started_from_its_time_on_for_less_than_half_an_hour() {
        let folder = Folder::new();
        let diary = planned(&folder, "daily 08:00");
        for (now, is_due) in [("2026-12-29 07:59:59", false), (TUESDAY, true), ("2026-12-29 08:29:59", true), ("2026-12-29 08:30", false)] {
            assert_eq!(due(&diary, now), if is_due { vec![tuesday()] } else { vec![] }, "{now}");
        }
        assert_eq!(diary.page(at(TUESDAY), &Default::default()).due[0].until, at("2026-12-29 08:30"));
    }

    #[test]
    fn it_is_begun_on_the_disk_before_it_is_done_and_never_twice() {
        let folder = Folder::new();
        let mut one = planned(&folder, "daily 08:00");
        let started = one.start(tuesday(), at("2026-12-29 08:05")).expect("written").expect("due");
        // what is to be done and what he said are two things: his words alone would plan it once more
        assert_eq!((started.task.as_str(), started.words.as_str()), ("Hava durumunu söyle", WORDS));
        // a second touch, and one after the app was ended in the middle
        assert_eq!(one.start(tuesday(), at("2026-12-29 08:05:01")).expect("read"), None);
        let mut again = diary(&folder);
        again.recover(&Default::default(), at("2026-12-29 08:06")).expect("restarted");
        assert_eq!(again.start(tuesday(), at("2026-12-29 08:06")).expect("read"), None);
        assert_eq!(due(&again, "2026-12-29 08:06"), []);
        // the next day it is due as ever
        assert_eq!(due(&again, "2026-12-30 08:01").len(), 1);
        // nobody knows what came of it, and he reads that for two days
        let troubles = again.page(at("2026-12-29 08:06"), &Default::default()).troubles;
        assert_eq!(troubles.iter().map(|trouble| trouble.is_uncertain).collect::<Vec<_>>(), [true]);
        again.own_up(at("2026-12-31 09:00")).expect("written");
        assert!(!again.page(at("2026-12-31 09:00"), &Default::default()).troubles.iter().any(|trouble| trouble.is_uncertain));
    }

    #[test]
    fn whoever_saw_how_it_ended_reads_nothing_more_of_it() {
        let folder = Folder::new();
        let mut diary = planned(&folder, "daily 08:00");
        diary.start(tuesday(), at("2026-12-29 08:05")).expect("written").expect("due");
        let said = Said { text: "Sunny.".into(), has_worked: true };
        diary.ended("test", Some(said.clone()), at("2026-12-29 08:06")).expect("written");
        assert_eq!(diary.plans.all()[0].last, Some(schedule::Last { at: at(TUESDAY), said }));
        assert_eq!(diary.page(at("2026-12-29 08:06"), &Default::default()).troubles, []);
        assert_eq!(due(&diary, "2026-12-30 08:01").len(), 1);
    }

    #[test]
    fn what_nobody_started_is_told_once_and_comes_again() {
        let folder = Folder::new();
        let mut diary = planned(&folder, "daily 08:00");
        // the app is opened two days later: only the last time is worth a word
        for _ in 0..2 {
            diary.own_up(at("2026-12-30 21:00")).expect("written");
            let page = diary.page(at("2026-12-30 21:00"), &Default::default());
            assert_eq!(page.troubles, [Trouble { occurrence: Occurrence { plan: 1, at: at("2026-12-30 08:00") }, task: "Hava durumunu söyle".into(), is_uncertain: false }]);
            assert_eq!(page.plans.len(), 1);
        }
        assert_eq!(due(&diary, "2026-12-31 08:01").len(), 1);
    }

    #[test]
    fn one_for_a_single_time_goes_when_it_is_begun_or_missed() {
        let folder = Folder::new();
        let mut diary = planned(&folder, TUESDAY);
        assert!(diary.start(tuesday(), at("2026-12-29 08:29")).expect("written").is_some());
        assert_eq!(diary.page(at("2026-12-29 08:29"), &Default::default()).plans, []);
        let folder = Folder::new();
        let mut diary = planned(&folder, TUESDAY);
        diary.own_up(at("2026-12-29 08:30")).expect("written");
        let page = diary.page(at("2026-12-29 08:30"), &Default::default());
        assert_eq!((page.plans.len(), page.troubles.len()), (0, 1));
    }

    #[test]
    fn a_plan_of_a_place_can_be_started_once_he_has_arrived() {
        let folder = Folder::new();
        let mut diary = planned(&folder, "arrive home");
        let page = diary.page(at("2026-12-29 08:00"), &Default::default());
        assert_eq!((page.plans[0].slots.len(), page.due.len()), (0, 0));
        assert_eq!(page.plans[0].line.watch.as_ref().map(|watch| (watch.place.as_str(), watch.edge)), Some(("home", Edge::Arrive)));
        diary.reached("home", Edge::Arrive, at("2026-12-29 08:00")).expect("written");
        let there = Occurrence { plan: 1001, at: at("2026-12-29 08:00") };
        assert_eq!(due(&diary, "2026-12-29 08:10"), [there]);
        assert!(diary.start(there, at("2026-12-29 08:10")).expect("written").is_some());
        assert_eq!(diary.page(at("2026-12-29 08:10"), &Default::default()).plans, []);
    }

    #[test]
    fn a_page_that_is_out_of_date_starts_nothing_else() {
        let folder = Folder::new();
        let mut diary = planned(&folder, "daily 08:00");
        // he took it away, and the number went to another one
        assert!(diary.remove(1).expect("written"));
        diary.plans.add(schedule::parse("daily 08:10").expect("a plan"), "Işıkları kapat", "ışıkları kapat", at("2026-12-28 13:00")).expect("written");
        assert_eq!(diary.plans.all()[0].id, 1);
        assert_eq!(diary.start(tuesday(), at("2026-12-29 08:12")).expect("read"), None);
        assert_eq!(diary.start(Occurrence { plan: 1, at: at("2026-12-28 08:10") }, at("2026-12-29 08:12")).expect("read"), None);
        assert!(diary.start(Occurrence { plan: 1, at: at("2026-12-29 08:10") }, at("2026-12-29 08:12")).expect("written").is_some());
    }

    #[test]
    fn a_disk_that_refuses_lets_nothing_begin() {
        for name in ["owed", "plans"] {
            let folder = Folder::new();
            let mut one = planned(&folder, "daily 08:00");
            let plain = folder.0.join("plans.new");
            let in_the_way = if name == "plans" { plain } else { folder.0.join("owed.new") };
            std::fs::create_dir(&in_the_way).expect("made");
            assert!(one.start(tuesday(), at("2026-12-29 08:05")).is_err(), "{name}");
            std::fs::remove_dir(&in_the_way).expect("gone");
            // he touches it once more
            assert!(diary(&folder).start(tuesday(), at("2026-12-29 08:06")).expect("written").is_some(), "{name}");
        }
    }

    #[test]
    fn now_consumes_only_overlapping_times_and_rechecks_the_row() {
        let folder = Folder::new();
        let mut book = planned(&folder, "daily 08:00");
        let before = at("2026-12-29 07:59");
        let selection = Selection::Now(book.plans.all()[0].key());
        let started = book.start_run(&selection, "first", before).expect("written").expect("begun");
        assert_eq!(started.words, WORDS);
        assert!(due(&book, TUESDAY).is_empty());
        assert_eq!(book.start_run(&selection, "second", at(TUESDAY)).expect("read"), None);
        let said = Said { text: "Sunny.".into(), has_worked: true };
        book.ended("first", Some(said.clone()), at("2026-12-29 08:02")).expect("finished");
        let mut again = diary(&folder);
        assert_eq!(again.plans.all()[0].last, Some(schedule::Last { at: before, said }));
        assert_eq!(again.start_run(&selection, "again", at("2026-12-29 08:03")).expect("read"), None);
        assert!(due(&again, "2026-12-29 08:03").is_empty());
        assert_eq!(due(&again, "2026-12-30 08:00").len(), 1);
        assert!(again.remove(1).expect("removed"));
        again.plans.add(schedule::parse(TUESDAY).expect("once"), "Another", "Another once", before).expect("planned");
        let key = again.plans.all()[0].key();
        let stale = PlanKey { task: "Weather".into(), ..key.clone() };
        assert!(!again.plans.pause(&stale, true, before).expect("read"));
        assert_eq!(again.start_run(&Selection::Now(stale), "stale", before).expect("read"), None);
        assert!(again.start_run(&Selection::Now(key), "once", before).expect("written").is_some());
        assert!(again.plans.all().is_empty());
    }

    #[test]
    fn starting_now_when_already_due_keeps_the_due_time() {
        let folder = Folder::new();
        let mut book = planned(&folder, "daily 08:00");
        let selection = Selection::Now(book.plans.all()[0].key());
        let now = at("2026-12-29 08:05");
        book.start_run(&selection, "first", now).expect("written").expect("begun");
        book.ended("first", Some(Said { text: "Sunny.".into(), has_worked: true }), now).expect("finished");
        assert_eq!(diary(&folder).plans.all()[0].last.as_ref().expect("last").at, at(TUESDAY));
    }

    #[test]
    fn a_job_finished_on_another_page_leaves_its_sentence_with_the_plan() {
        use crate::core::job::{Gate, Job, Need};
        use crate::here::desk::Desk;
        use crate::store::Passing;
        use std::sync::Arc;

        let folder = Folder::new();
        let desk = Arc::new(Desk::default());
        desk.turn().lay_out(Passing::default());
        let mut book = planned(&folder, "daily 08:00");
        let now = at(TUESDAY);
        let mut page = desk.page("first").expect("open");
        book.start_run(&Selection::Now(book.plans.all()[0].key()), "first", now).expect("written").expect("begun");
        let gate = Gate::by_hand(Need::Login, "Sign in", "Weather", "weather", &Default::default(), now);
        crate::jobs::save(&mut page, Job::of_one("first", WORDS, true, gate, &[], now)).expect("saved");
        book.ended("first", None, now).expect("rests");
        drop(page);
        let mut book = diary(&folder);
        book.recover(&desk.turn(), now).expect("waiting");
        assert!(book.plans.all()[0].running.is_some());
        let mut other = desk.page("first").expect("resumed");
        crate::jobs::end(&mut other, "first", "Sunny.", true).expect("done");
        drop(other);
        book.recover(&desk.turn(), now).expect("over");
        let last = diary(&folder).plans.all()[0].last.clone().expect("last");
        assert_eq!(last.said, Said { text: "Sunny.".into(), has_worked: true });
    }

    #[test]
    fn what_waits_for_him_since_yesterday_makes_way_for_today() {
        let folder = Folder::new();
        let mut book = planned(&folder, "daily 08:00");
        let due = |day: &str| Selection::Due { plan: 1, at: at(&format!("{day} 08:00")), task: None };
        let said = |text: &str| Some(Said { text: text.into(), has_worked: true });
        book.start_run(&due("2026-12-29"), "first", at("2026-12-29 08:01")).expect("written").expect("begun");
        book.ended("first", None, at("2026-12-29 08:02")).expect("it waits for a sign-in");
        book.start_run(&due("2026-12-30"), "second", at("2026-12-30 08:01")).expect("written").expect("begun");
        // what comes of the old one is not told as today's
        book.ended("first", said("Old."), at("2026-12-30 08:02")).expect("stopped");
        assert_eq!(book.plans.all()[0].last, None);
        book.ended("second", said("New."), at("2026-12-30 08:03")).expect("finished");
        let last = book.plans.all()[0].last.clone().expect("last");
        assert_eq!((last.at, last.said.text.as_str()), (at("2026-12-30 08:00"), "New."));
    }

    #[test]
    fn paused_plans_have_no_alerts_arrivals_or_misses() {
        for when in ["daily 08:00", "every arrive home", TUESDAY] {
            let folder = Folder::new();
            let mut book = planned(&folder, when);
            let key = book.plans.all()[0].key();
            let before = at("2026-12-29 07:00");
            let later = at("2026-12-29 09:00");
            assert!(book.plans.pause(&key, true, before).expect("paused"));
            book.reached("home", Edge::Arrive, at(TUESDAY)).expect("not watched");
            let mut book = diary(&folder);
            book.own_up(later).expect("nothing missed");
            let page = book.page(later, &Default::default());
            let row = &page.plans[0];
            assert!(row.line.is_paused && row.slots.is_empty() && row.line.watch.is_none() && row.line.next.is_none());
            assert!(page.due.is_empty() && page.troubles.is_empty() && row.line.last.is_none());
            assert!(book.plans.pause(&row.line.key, false, later).expect("resumed"));
            let resumed = book.page(later, &Default::default());
            assert!(resumed.due.is_empty() && resumed.troubles.is_empty());
            assert_eq!(resumed.plans.is_empty(), when == TUESDAY);
            if when.contains("home") {
                assert_eq!(resumed.plans[0].line.kind, schedule::Kind::Place { is_every: true });
                assert!(resumed.plans[0].line.watch.is_some());
            }
        }
    }

    #[test]
    fn ios_is_told_each_time_as_it_takes_it() {
        let of = |when: &str| slots(&schedule::parse(when).expect("a plan"));
        assert_eq!(of("daily 08:00"), [Slot::Daily { hour: 8, minute: 0 }]);
        assert_eq!(of("weekends 10:30"), [Slot::Weekly { day: 6, hour: 10, minute: 30 }, Slot::Weekly { day: 7, hour: 10, minute: 30 }]);
        assert_eq!(serde_json::to_string(&of("2027-01-02 07:05")).expect("written"), r#"[{"kind":"once","date":"2027-01-02","hour":7,"minute":5}]"#);
    }

    #[test]
    fn nothing_of_a_plan_is_readable_on_the_disk() {
        let folder = Folder::new();
        let mut diary = planned(&folder, "daily 08:00");
        diary.start(tuesday(), at("2026-12-29 08:05")).expect("written");
        for file in std::fs::read_dir(&folder.0).expect("a folder") {
            let path = file.expect("a file").path();
            assert_eq!(path.extension().and_then(|end| end.to_str()), Some("sealed"));
            assert!(!String::from_utf8_lossy(&std::fs::read(&path).expect("read")).contains("hava"), "{}", path.display());
        }
    }
}

#[cfg(test)]
mod page_tests {
    use super::*;
    use crate::store::tests::Folder;
    use serde_json::json;

    #[test]
    fn old_plans_read_as_active_and_keep_the_old_fields() {
        let old = json!({"id":1,"task":"Weather","words":"Daily weather","since":"2026-12-28T07:00:00","when":{"kind":"weekly","days":[1],"at":"08:00:00"}});
        let plan: Plan = serde_json::from_value(old.clone()).expect("from before");
        let new = serde_json::to_value(plan).expect("written");
        for (key, value) in old.as_object().expect("a plan") {
            assert_eq!(new[key], *value);
        }
        assert_eq!(new["is_paused"], false);
    }

    #[test]
    fn both_the_next_time_and_the_missed_one_stand_on_the_page() {
        let folder = Folder::new();
        let mut diary = Diary::load_from(&folder.0, &Seal::new(&[7; 32])).expect("opened");
        let now = "2026-12-29 09:00".parse().expect("time");
        diary.plans.add(schedule::parse("weekdays 08:00").expect("weekly"), "Weather", "Daily weather", "2026-12-28 12:00".parse().expect("time")).expect("planned");
        diary.own_up(now).expect("missed");
        let page = serde_json::to_value(diary.page(now, &Default::default())).expect("a page");
        let row = &page["plans"][0];
        assert_eq!(row["kind"], "weekly");
        assert_eq!(row["days"], json!([1,2,3,4,5]));
        assert_eq!(row["next"], "2026-12-30T08:00:00");
        assert_eq!(row["last"]["at"], "2026-12-29T08:00:00");
        assert_eq!(row["last"]["has_worked"], false);
        assert_eq!(row["last"]["text"], MISSED.now());
    }
}
