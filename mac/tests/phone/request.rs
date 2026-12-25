//! One request on the simulated phone, with whoever thinks and whoever judges played by the test.

use freefall::agent::{Agent, Report, Task};
use freefall::brain::BrainError;
use freefall::consent::{AskOwner, Consent};
use freefall::core::guard::{Limits, Mode};
use freefall::core::job::Job;
use freefall::jobs::Book;
use freefall::ports::Mind;
use freefall::seal::Seal;
use freefall::store::{Keep, Plans, StoreError};
use tokio::sync::watch;

use super::{Fate, World, catalog};

/// Says the same to everything, and keeps what it was asked.
pub struct Voice {
    lines: &'static [&'static str],
    at: usize,
    pub asked: Vec<String>,
}

impl Voice {
    pub fn new(lines: &'static [&'static str]) -> Self {
        Self { lines, at: 0, asked: Vec::new() }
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
        Ok(self.lines.get(self.at - 1).map(|line| (*line).to_owned()))
    }
}

/// No job is kept here.
struct Nowhere;

impl Keep for Nowhere {
    fn all(&self) -> &[Job] {
        &[]
    }

    fn replace(&mut self, _jobs: Vec<Job>) -> Result<(), StoreError> {
        Ok(())
    }
}

/// `owner` answers the questions to him. Without him nobody does.
pub async fn carry_out(world: &World, said: &str, known: Vec<String>, claude: &mut Voice, judge: &mut Voice, owner: Option<AskOwner>) -> Report {
    let (fate, mut nowhere) = (Fate::new(&[]), Nowhere);
    let mut plans = Plans::load_from(&std::env::temp_dir().join("freefall-tests-without-plans"), &Seal::new(&[7; 32])).expect("no plans");
    let (_stop, stopped) = watch::channel(false);
    let task = Task {
        request: said, words: said, plans: &mut plans, facts: Vec::new(), is_following: false, known, limits: Limits { may_change: true, apps: None },
        consent: Consent { mode: Mode::Smart, judge: Some(judge), owner }, book: Book::new(&mut nowhere, "a1", said, None), hands: None, stopped,
    };
    Agent::run(&mut world.phone(&fate), claude, &catalog(), task, None, &|_| {}).await.expect("the phone is there")
}
