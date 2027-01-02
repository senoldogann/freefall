//! What is planned on a phone that works alone. Nothing of ours runs at a set time there, so iOS says that a time has come and the owner starts the plan. It is begun on the
//! disk before it is done, so whatever ends the app then, it is not done twice.

use std::path::Path;

use jiff::civil::{Date, DateTime, Time};
use serde::{Deserialize, Serialize};

use crate::core::schedule::{self, Edge, Plan, Said, Watch, When};
use crate::language::{Both, both};
use crate::seal::Seal;
use crate::store::{Debts, Plans, StoreError};


/// A time of a plan as it stands before him. A number alone is given again when the plan that had it is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Occurrence {
    pub plan: u32,
    pub at: DateTime,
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
    pub id: u32,
    pub task: String,
    pub when: String,
    pub slots: Vec<Slot>,
    /// Only of a plan of a place, which iOS is not told of as of a time: the app watches it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub watch: Option<Watch>,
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
            self.plans.begin(&plan, now, || {
                self.debts.owe(&plan, at)?;
                self.debts.settle(plan.id, Said { text: MISSED.into(), has_worked: false })
            })?;
        }
        self.debts.keep(now)
    }

    pub fn page(&self, now: DateTime) -> Page {
        let row = |plan: &Plan| Row { id: plan.id, task: plan.task.clone(), when: schedule::for_owner(&plan.when), slots: slots(&plan.when), watch: plan.when.watch() };
        let due = |plan: &Plan| schedule::due_since(plan, now).map(|at| Due { occurrence: Occurrence { plan: plan.id, at }, until: schedule::too_late(at) });
        let trouble = |debt: &schedule::Owed| Trouble { occurrence: Occurrence { plan: debt.plan, at: debt.at }, task: debt.task.clone(), is_uncertain: debt.result.is_none() };
        Page {
            plans: self.plans.all().iter().map(row).collect(),
            due: self.plans.all().iter().filter_map(due).collect(),
            troubles: schedule::to_tell(self.debts.all(), self.plans.all(), now).iter().map(trouble).collect(),
        }
    }

    /// He has arrived at this place or left it. What is planned for that is due from then on, like what has a time.
    pub fn reached(&mut self, place: &str, edge: Edge, at: DateTime) -> Result<(), StoreError> {
        self.plans.reach(place, edge, at)
    }

    /// The plan that is due then. `None` if it is not due any more, or if that is another plan by now.
    fn due(&self, occurrence: Occurrence, now: DateTime) -> Option<&Plan> {
        self.plans.all().iter().find(|plan| plan.id == occurrence.plan && schedule::due_since(plan, now) == Some(occurrence.at))
    }

    /// What it would ask for, to see first whether anybody can do that. Nothing is begun by it.
    pub fn look_up(&self, occurrence: Occurrence, now: DateTime) -> Option<Started> {
        self.due(occurrence, now).map(|plan| Started { task: plan.task.clone(), words: plan.words.clone() })
    }

    /// Begins it. After an error, or with `None` as in `look_up`, nothing may be done.
    pub fn start(&mut self, occurrence: Occurrence, now: DateTime) -> Result<Option<Started>, StoreError> {
        let Some(plan) = self.due(occurrence, now).cloned() else { return Ok(None) };
        let is_begun = self.plans.begin(&plan, now, || self.debts.owe(&plan, now))?;
        Ok(is_begun.then_some(Started { task: plan.task, words: plan.words }))
    }

    /// He has seen how it ended.
    pub fn ended(&mut self, plan: u32) -> Result<(), StoreError> {
        self.debts.told_latest(plan)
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
        diary.page(at(now)).due.iter().map(|due| due.occurrence).collect()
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
        assert_eq!(diary.page(at(TUESDAY)).due[0].until, at("2026-12-29 08:30"));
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
        assert_eq!(again.start(tuesday(), at("2026-12-29 08:06")).expect("read"), None);
        assert_eq!(due(&again, "2026-12-29 08:06"), []);
        // the next day it is due as ever
        assert_eq!(due(&again, "2026-12-30 08:01").len(), 1);
        // nobody knows what came of it, and he reads that for two days
        let troubles = again.page(at("2026-12-29 08:06")).troubles;
        assert_eq!(troubles.iter().map(|trouble| trouble.is_uncertain).collect::<Vec<_>>(), [true]);
        again.own_up(at("2026-12-31 09:00")).expect("written");
        assert!(!again.page(at("2026-12-31 09:00")).troubles.iter().any(|trouble| trouble.is_uncertain));
    }

    #[test]
    fn whoever_saw_how_it_ended_reads_nothing_more_of_it() {
        let folder = Folder::new();
        let mut diary = planned(&folder, "daily 08:00");
        diary.start(tuesday(), at("2026-12-29 08:05")).expect("written").expect("due");
        diary.ended(1).expect("written");
        assert_eq!(diary.page(at("2026-12-29 08:06")).troubles, []);
        assert_eq!(due(&diary, "2026-12-30 08:01").len(), 1);
    }

    #[test]
    fn what_nobody_started_is_told_once_and_comes_again() {
        let folder = Folder::new();
        let mut diary = planned(&folder, "daily 08:00");
        // the app is opened two days later: only the last time is worth a word
        for _ in 0..2 {
            diary.own_up(at("2026-12-30 21:00")).expect("written");
            let page = diary.page(at("2026-12-30 21:00"));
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
        assert_eq!(diary.page(at("2026-12-29 08:29")).plans, []);
        let folder = Folder::new();
        let mut diary = planned(&folder, TUESDAY);
        diary.own_up(at("2026-12-29 08:30")).expect("written");
        let page = diary.page(at("2026-12-29 08:30"));
        assert_eq!((page.plans.len(), page.troubles.len()), (0, 1));
    }

    #[test]
    fn a_plan_of_a_place_can_be_started_once_he_has_arrived() {
        let folder = Folder::new();
        let mut diary = planned(&folder, "arrive home");
        let page = diary.page(at("2026-12-29 08:00"));
        assert_eq!((page.plans[0].slots.len(), page.due.len()), (0, 0));
        assert_eq!(page.plans[0].watch.as_ref().map(|watch| (watch.place.as_str(), watch.edge)), Some(("home", Edge::Arrive)));
        diary.reached("home", Edge::Arrive, at("2026-12-29 08:00")).expect("written");
        let there = Occurrence { plan: 1001, at: at("2026-12-29 08:00") };
        assert_eq!(due(&diary, "2026-12-29 08:10"), [there]);
        assert!(diary.start(there, at("2026-12-29 08:10")).expect("written").is_some());
        assert_eq!(diary.page(at("2026-12-29 08:10")).plans, []);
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
