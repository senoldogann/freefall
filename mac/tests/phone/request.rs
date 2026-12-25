//! One request on the simulated phone, with whoever thinks and whoever judges played by the test.

use freefall::agent::{Agent, Hands, Report, Start, Task};
use freefall::brain::BrainError;
use freefall::consent::{AskOwner, Consent, Judge};
use freefall::core::guard::{Limits, Mode};
use freefall::core::job::Job;
use freefall::jobs::Book;
use freefall::ports::{Device, Mind};
use freefall::seal::Seal;
use freefall::store::{Keep, Layouts, Plans, StoreError};
use tokio::sync::watch;

use super::{Fate, World, catalog, nowhere};

/// Says the same to everything, and keeps what it was asked.
pub struct Voice {
    lines: &'static [&'static str],
    /// What it says from the second question on, if that is something else.
    later: Option<&'static [&'static str]>,
    at: usize,
    pub asked: Vec<String>,
}

impl Voice {
    pub fn new(lines: &'static [&'static str]) -> Self {
        Self { lines, later: None, at: 0, asked: Vec::new() }
    }

    pub fn then(&mut self, lines: &'static [&'static str]) {
        self.later = Some(lines);
    }
}

impl Mind for Voice {
    async fn ask(&mut self, message: &str, _picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.asked.push(message.to_owned());
        self.at = 0;
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        self.at += 1;
        let lines = self.later.filter(|_| self.asked.len() > 1).unwrap_or(self.lines);
        Ok(lines.get(self.at - 1).map(|line| (*line).to_owned()))
    }
}

/// No job is kept here.
pub struct Nowhere;

impl Keep for Nowhere {
    fn all(&self) -> &[Job] {
        &[]
    }

    fn replace(&mut self, _jobs: Vec<Job>) -> Result<(), StoreError> {
        Ok(())
    }
}

/// Who works on a request, and what stays from one to the next.
pub struct Team {
    pub claude: Voice,
    pub judge: Judge<Voice>,
    /// He answers the questions that are put to him. Without him nobody does.
    pub owner: Option<AskOwner>,
    pub layouts: Layouts,
}

impl Team {
    pub fn new(claude: &'static [&'static str], judge: &'static [&'static str]) -> Self {
        Self { claude: Voice::new(claude), judge: Judge::new(Voice::new(judge)), owner: None, layouts: Layouts::load_from(&nowhere(), &Seal::new(&[7; 32])).expect("nothing kept") }
    }
}

pub async fn carry_out(world: &World, said: &str, known: Vec<String>, team: &mut Team) -> Report {
    let fate = Fate::new(&[]);
    carry_out_on(&mut world.phone(&fate), said, known, None, team).await
}

/// The same on whatever phone, with our app on it if there is one.
pub async fn carry_out_on(phone: &mut impl Device, said: &str, known: Vec<String>, hands: Option<Hands>, team: &mut Team) -> Report {
    let mut no_jobs = Nowhere;
    let mut plans = Plans::load_from(&nowhere(), &Seal::new(&[7; 32])).expect("no plans");
    let (_stop, stopped) = watch::channel(false);
    let Team { claude, judge, owner, layouts } = team;
    let task = Task {
        request: said, words: said, plans: &mut plans, layouts, facts: Vec::new(), is_following: false, known, limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(judge), owner: owner.clone() }, book: Book::new(&mut no_jobs, "a1", said, None), hands, web: None, stopped,
    };
    Agent::run(phone, claude, &catalog(), task, Start::Blank, &|_| {}).await.expect("the phone is there")
}
