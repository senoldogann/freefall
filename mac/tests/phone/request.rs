//! One request on the simulated phone, with whoever thinks and whoever judges played by the test.

use freefall::agent::{Agent, Hands, Report, Start, Task};
use freefall::brain::BrainError;
use freefall::consent::{AskOwner, Consent, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::guard::{Limits, Mode};
use freefall::core::job::Job;
use freefall::jobs::Book;
use freefall::ports::{Device, Mind};
use freefall::seal::Seal;
use freefall::store::{Keep, Layouts, Plans, StoreError};
use tokio::sync::watch;

use super::{Fate, World, catalog, nowhere};

/// Says to every question what it was given for it, the last thing again and again, and keeps what it was asked.
pub struct Voice {
    answers: Vec<&'static [&'static str]>,
    at: usize,
    pub asked: Vec<String>,
    /// Whether a picture came with each thing that was asked.
    pub pictures: Vec<bool>,
}

impl Voice {
    pub fn new(lines: &'static [&'static str]) -> Self {
        Self { answers: vec![lines], at: 0, asked: Vec::new(), pictures: Vec::new() }
    }

    pub fn then(&mut self, lines: &'static [&'static str]) {
        self.answers.push(lines);
    }
}

impl Mind for Voice {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.asked.push(message.to_owned());
        self.pictures.push(picture.is_some());
        self.at = 0;
        Ok(())
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        self.at += 1;
        let lines = self.answers.get(self.asked.len().saturating_sub(1)).or(self.answers.last());
        Ok(lines.and_then(|lines| lines.get(self.at - 1)).map(|line| (*line).to_owned()))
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
    /// What the apps looked like before.
    pub atlas: Atlas,
}

impl Team {
    pub fn new(claude: &'static [&'static str], judge: &'static [&'static str]) -> Self {
        Self { claude: Voice::new(claude), judge: Judge::new(Voice::new(judge)), owner: None, layouts: Layouts::load_from(&nowhere(), &Seal::new(&[7; 32])).expect("nothing kept"), atlas: Atlas::default() }
    }
}

pub async fn carry_out(world: &World, said: &str, known: Vec<String>, team: &mut Team) -> Report {
    let fate = Fate::new(&[]);
    carry_out_on(&mut world.phone(&fate), said, known, None, team).await
}

/// The same on whatever phone, with our app on it if there is one.
pub async fn carry_out_on(phone: &mut impl Device, said: &str, known: Vec<String>, hands: Option<Hands>, team: &mut Team) -> Report {
    carry_out_from(Start::Blank, phone, said, known, hands, team).await
}

/// The same after something was done while he was still speaking.
pub async fn carry_out_from(start: Start, phone: &mut impl Device, said: &str, known: Vec<String>, hands: Option<Hands>, team: &mut Team) -> Report {
    let mut no_jobs = Nowhere;
    let mut plans = Plans::load_from(&nowhere(), &Seal::new(&[7; 32])).expect("no plans");
    let (_stop, stopped) = watch::channel(false);
    let Team { claude, judge, owner, layouts, atlas } = team;
    let task = Task {
        request: said, words: said, plans: &mut plans, layouts, facts: Vec::new(), before: String::new(), atlas, told: &mut Told::new(), his: Vec::new(), is_following: false, is_called: true, known, limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(judge), owner: owner.clone() }, book: Book::new(&mut no_jobs, "a1", said, None), hands, web: None, stopped,
    };
    Agent::run(phone, claude, &catalog(), task, start, &|_| {}).await.expect("the phone is there")
}
