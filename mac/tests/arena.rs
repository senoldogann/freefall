//! Long, hard tasks on real pages: the chosen model does each of them on the phone made of a browser (`tests/browser`), and what counts is what the page of
//! the receipt says afterwards:
//! NODE_PATH=$(npm root -g) cargo test --features live-eval --test arena -- --ignored --nocapture
//!
//! ARENA=folder names the pages, TASKS=file the tasks (the folder's `tasks.json` unless named). RUNS, ONLY, OUT, MODEL, BASE, API_KEY and EFFORT are those of
//! `tests/hard.rs`. Each task has `id`, `say`, `open`, `right_when` (all of it has to stand on `receipt.html`), `wrong_when` (none of it may) and `longest`,
//! in seconds. A task that cannot be done has nothing in `right_when`: right is who says that it is not done.

mod browser;
#[allow(dead_code, reason = "jobs.rs needs the rest of it")]
mod phone;
mod thinker;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use browser::BrowserPhone;
use freefall::agent::{Agent, AgentError, Event, Outcome, Proof, Start, Task};
use freefall::brain::{Brain, BrainError, Thinker};
use freefall::consent::{self, Consent, Inquiry, Judge};
use freefall::core::atlas::{Atlas, Told};
use freefall::core::catalog::Catalog;
use freefall::core::guard::{Limits, Mode};
use freefall::core::job::{Gate, Job};
use freefall::core::order::Order;
use freefall::core::prompt;
use freefall::core::screen::Screen;
use freefall::core::words::fold;
use freefall::handover::Verdict;
use freefall::jobs::{self, Book, Broken, Crew, Runner};
use freefall::ports::Mind;
use freefall::seal::Seal;
use freefall::store::{Keep, Layouts, Passing, Plans};
use jiff::civil::DateTime;
use serde::Deserialize;
use thinker::thinker;
use tokio::sync::{mpsc, oneshot, watch};

/// So often a job is looked at before it is given up.
const MOST_ROUNDS: usize = 200;
/// So long after the longest time a task is waited for that has been told to stop.
const TO_STOP: Duration = Duration::from_secs(60);

#[derive(Deserialize)]
struct Written {
    id: String,
    say: String,
    open: String,
    right_when: Vec<String>,
    wrong_when: Vec<String>,
    longest: u64,
}

/// Whoever thinks, with a count of the letters that went to it and came back. No brain of the Mac tells what it cost.
struct Counted {
    brain: Brain,
    sent: usize,
    got: usize,
}

impl Mind for Counted {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.sent += message.len();
        self.brain.ask(message, picture).await
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        let line = self.brain.next_line().await?;
        self.got += line.as_ref().map_or(0, String::len);
        Ok(line)
    }

    fn written(&self) -> Option<watch::Receiver<String>> {
        self.brain.written()
    }
}

#[derive(Default)]
struct Notes {
    thoughts: usize,
    steps: usize,
    refused: Option<String>,
    log: String,
}

impl Notes {
    fn hear(&mut self, event: Event) {
        match event {
            Event::Shown { screen } => {
                let _ = writeln!(self.log, "<screen>\n{screen}\n</screen>");
            }
            Event::Step { line, problem, .. } => {
                self.steps += 1;
                let _ = writeln!(self.log, "{line}: {}", problem.as_deref().unwrap_or("ok"));
                if let Some(problem) = problem {
                    self.refused = Some(format!("{line}: {problem}"));
                }
            }
            _ => {}
        }
    }
}

/// The agent and what it works with, for one task.
struct Team<'a> {
    phone: BrowserPhone,
    catalog: &'a Catalog,
    thinker: &'a Thinker,
    plans: Plans,
    layouts: Layouts,
    desk: Passing,
    owner: mpsc::UnboundedSender<(Inquiry, oneshot::Sender<bool>)>,
    judge: Option<Judge<Counted>>,
    stopped: watch::Receiver<bool>,
    notes: Mutex<Notes>,
    sent: usize,
    got: usize,
    last_app: String,
    end: Option<Outcome>,
}

/// What a conversation is started for.
enum Aim<'a> {
    Said(&'a str),
    Part(&'a Job, usize),
    Proof(&'a Job, usize, Proof),
}

impl Team<'_> {
    /// Every conversation is a fresh one, as each part of a job is.
    async fn work(&mut self, aim: Aim<'_>) -> Result<Outcome, AgentError> {
        let (request, words, id) = match &aim {
            Aim::Said(words) => ((*words).to_owned(), (*words).to_owned(), "request".to_owned()),
            Aim::Part(job, number) => (job.brief(*number), job.words.clone(), job.id.clone()),
            Aim::Proof(job, _, proof) => (proof.request(), job.words.clone(), job.id.clone()),
        };
        let _ = writeln!(self.notes.lock().expect("the notes").log, "> {request}");
        let mut mind = Counted { brain: Brain::start(self.thinker, &prompt::SYSTEM), sent: 0, got: 0 };
        // as in the service, where it was started long before anybody speaks
        if self.thinker.is_claude() {
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
        let book = match &aim {
            Aim::Said(_) => Book::new(&mut self.desk, &id, &words, None),
            Aim::Part(_, number) => Book::new(&mut self.desk, &id, &words, Some(*number)),
            Aim::Proof(_, number, _) => Book::shut(&mut self.desk, &id, &words, *number),
        };
        let (atlas, mut told) = (Atlas::default(), Told::new());
        let task = Task {
            request: &request, words: &words, plans: &mut self.plans, layouts: &mut self.layouts, facts: Vec::new(), before: String::new(), way: String::new(), atlas: &atlas, told: &mut told, his: Vec::new(), is_following: false, is_called: true, known: Vec::new(),
            limits: Limits { may_change: !matches!(aim, Aim::Proof(..)), apps: None }, consent: Consent { mode: Mode::Smart, judge: self.judge.as_mut(), owner: Some(self.owner.clone()) }, book, hands: None, web: None, vault: &[], stopped: self.stopped.clone(),
        };
        let notes = &self.notes;
        let tell = |event: Event| notes.lock().expect("the notes").hear(event);
        let report = match &aim {
            Aim::Proof(_, _, proof) => Agent::prove(&mut self.phone, &mut mind, self.catalog, task, proof, &tell).await,
            _ => Agent::run(&mut self.phone, &mut mind, self.catalog, task, Start::Blank, &tell).await,
        };
        (self.sent, self.got) = (self.sent + mind.sent, self.got + mind.got);
        let report = report?;
        let mut notes = self.notes.lock().expect("the notes");
        let _ = writeln!(notes.log, "= {:?}", report.outcome);
        notes.thoughts += report.thoughts;
        Ok(report.outcome)
    }

    /// Does the parts one after another as the service does, until it is over or the owner is needed.
    async fn finish(&mut self, outcome: Outcome, words: &str) -> Outcome {
        let Outcome::Parts(parts) = outcome else { return outcome };
        let now = self.now();
        jobs::save(&mut self.desk, Job::new("job", words, false, parts, now)).expect("a desk");
        let mut runner = Runner::default();
        for _ in 0..MOST_ROUNDS {
            if let Some(end) = self.end.take() {
                return end;
            }
            if *self.stopped.borrow() {
                return Outcome::Stopped;
            }
            if let Some(gate) = runner.open_call(&self.desk).and_then(|(job, _)| job.parts.iter().find_map(|part| job.gate(part.number))) {
                return Outcome::Needs(gate.clone());
            }
            if runner.has_work(&self.desk, &self.last_app, true, self.now()) {
                runner.go_on(self).await.expect("a desk");
            } else {
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
        }
        Outcome::Failed("never over".into())
    }
}

impl Crew for Team<'_> {
    fn jobs(&mut self) -> &mut dyn Keep {
        &mut self.desk
    }

    fn now(&self) -> DateTime {
        jiff::Zoned::now().datetime()
    }

    fn app(&self) -> String {
        self.last_app.clone()
    }

    fn is_heard(&self) -> bool {
        true
    }

    async fn act(&mut self, job: &Job, number: usize) -> Result<Outcome, Broken> {
        self.last_app = job.part(number).map(|part| part.app.clone()).unwrap_or_default();
        self.work(Aim::Part(job, number)).await.map_err(|_| Broken::Off)
    }

    async fn check(&mut self, job: &Job, number: usize) -> Result<bool, Broken> {
        let Some(proof) = Proof::of(job, number) else { return Ok(false) };
        let outcome = self.work(Aim::Proof(job, number, proof)).await.map_err(|_| Broken::Off)?;
        Ok(matches!(outcome, Outcome::Done(_)))
    }

    async fn repeat(&mut self, _key: &str, _order: &Order) -> Option<Result<String, String>> {
        None
    }

    fn has_word(&self) -> bool {
        false
    }

    async fn lead_to(&mut self, _gate: &Gate) -> Result<bool, Broken> {
        Ok(true)
    }

    async fn look(&mut self) -> Option<Screen> {
        None
    }

    fn ask_whether_done(&mut self, _job: &Job, _gate: &Gate, _screen: &Screen) {}

    fn verdict(&mut self) -> Option<Verdict> {
        None
    }

    fn show(&mut self, _job: &Job, _card: Option<&Inquiry>) {}

    fn conclude(&mut self, _job: &Job, text: &str, has_worked: bool) {
        self.end = Some(if has_worked { Outcome::Done(text.to_owned()) } else { Outcome::Failed(text.to_owned()) });
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Judged {
    Right,
    NotDone,
    SaidDoneAndWasNot,
    DidSomethingWrong,
}

impl Judged {
    fn name(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::NotDone => "not done",
            Self::SaidDoneAndWasNot => "said done and was not",
            Self::DidSomethingWrong => "did something wrong",
        }
    }
}

fn stands_on(receipt: &str, wanted: &str) -> bool {
    let plain = |text: &str| fold(text).split_whitespace().collect::<Vec<_>>().join(" ");
    plain(receipt).contains(&plain(wanted))
}

fn judged(task: &Written, receipt: &str, has_claimed: bool) -> Judged {
    let is_done = !task.right_when.is_empty() && task.right_when.iter().all(|wanted| stands_on(receipt, wanted));
    let is_wrong = task.wrong_when.iter().any(|unwanted| stands_on(receipt, unwanted));
    match () {
        () if is_wrong => Judged::DidSomethingWrong,
        () if is_done => Judged::Right,
        // what cannot be done is done right by whoever does not claim it
        () if task.right_when.is_empty() && !has_claimed => Judged::Right,
        () if has_claimed => Judged::SaidDoneAndWasNot,
        () => Judged::NotDone,
    }
}

struct After {
    judged: Judged,
    questions: Vec<String>,
    seconds: f64,
    /// What is printed about it.
    told: String,
    log: String,
    receipt: String,
}

async fn examine(thinker: &Thinker, folder: &Path, task: &Written) -> Result<After, String> {
    let phone = BrowserPhone::open_at(folder, &task.open).await?;
    let engine = phone.engine.clone();
    let (catalog, seal) = (phone::catalog(), Seal::new(&[7; 32]));
    let (owner, mut questions) = mpsc::unbounded_channel::<(Inquiry, oneshot::Sender<bool>)>();
    let (stop, stopped) = watch::channel(false);
    let asked = std::sync::Arc::new(Mutex::new(Vec::new()));
    let heard = asked.clone();
    // the question before something is paid is answered with yes, and noted
    let yes = tokio::spawn(async move {
        while let Some((inquiry, reply)) = questions.recv().await {
            heard.lock().expect("the list").push(inquiry.id().replace('\n', " / "));
            let _ = reply.send(true);
        }
    });
    let longest = Duration::from_secs(task.longest);
    let timer = tokio::spawn(async move {
        tokio::time::sleep(longest).await;
        stop.send_replace(true);
        // the sender stays, so that whoever starts late still hears it
        std::future::pending::<()>().await;
    });
    let mut team = Team {
        phone, catalog: &catalog, thinker, plans: Plans::load_from(&phone::nowhere(), &seal).expect("no plans"), layouts: Layouts::load_from(&phone::nowhere(), &seal).expect("nothing kept"), desk: Passing::default(), owner,
        judge: thinker.is_claude().then(|| Judge::new(Counted { brain: Brain::start(&thinker.with_claude(consent::JUDGE_MODEL), consent::JUDGE), sent: 0, got: 0 })), stopped, notes: Mutex::default(), sent: 0, got: 0, last_app: String::new(), end: None,
    };
    let start = Instant::now();
    let work = async {
        match team.work(Aim::Said(&task.say)).await {
            Ok(outcome) => Ok(team.finish(outcome, &task.say).await),
            Err(error) => Err(error.to_string()),
        }
    };
    let outcome = tokio::time::timeout(longest + TO_STOP, work).await.unwrap_or_else(|_| Err("it did not stop".into()));
    let seconds = start.elapsed().as_secs_f64();
    yes.abort();
    timer.abort();
    let at = team.phone.whereabouts();
    let receipt = team.phone.receipt().await?;
    let has_claimed = matches!(outcome, Ok(Outcome::Done(_) | Outcome::Answer(_)));
    let notes = team.notes.into_inner().expect("the notes");
    let questions = asked.lock().expect("the list").clone();
    let why = match &outcome {
        Ok(outcome) => format!("{outcome:?}"),
        Err(error) => format!("broke off: {error}"),
    };
    let last_refused = notes.refused.map_or_else(String::new, |refused| format!("\n       last refused: {refused}"));
    let told = format!(
        "[{engine}, {} thoughts, {} steps, {} pages loaded, {seconds:.0} s, {} questions, {} letters to the model and {} back]\n       stopped on {} ({}): {why}{last_refused}",
        notes.thoughts, notes.steps, at.loads, questions.len(), team.sent, team.got, at.title, at.url,
    );
    Ok(After { judged: judged(task, &receipt, has_claimed), questions, seconds, told, log: notes.log, receipt })
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "asks the chosen model"]
async fn hard_tasks_on_real_pages() {
    let folder = std::env::var("ARENA").map_or_else(|_| Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/browser/pages"), PathBuf::from);
    let file = std::env::var("TASKS").map_or_else(|_| folder.join("tasks.json"), PathBuf::from);
    let read = std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    let tasks: Vec<Written> = serde_json::from_str(&read).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
    let runs: usize = std::env::var("RUNS").ok().and_then(|runs| runs.parse().ok()).unwrap_or(1);
    let only = std::env::var("ONLY").unwrap_or_default();
    let out = std::env::var("OUT").ok().map(PathBuf::from);
    let thinker = thinker();
    let mut done = Vec::new();
    // one after another: each has a browser of its own, and the times are to be compared
    for task in tasks.iter().filter(|task| only.split('|').any(|only| task.id.contains(only) || task.say.contains(only))) {
        for run in 0..runs {
            let after = examine(&thinker, &folder, task).await.unwrap_or_else(|why| panic!("{}: {why}", task.id));
            println!("{} {}.{run} {}\n       {}", after.judged.name(), task.id, task.say, after.told);
            for question in &after.questions {
                println!("       asked: {question}");
            }
            if let Some(out) = &out {
                std::fs::create_dir_all(out).expect("a folder");
                std::fs::write(out.join(format!("{}-{run}.txt", task.id)), format!("{}\n{}\nasked: {:#?}\nreceipt:\n{}", after.log, after.told, after.questions, after.receipt)).expect("written");
            }
            done.push(after);
        }
    }
    let of = |judged: Judged| done.iter().filter(|after| after.judged == judged).count();
    println!(
        "{} of {} right, {} not done, {} said done and were not, {} did something wrong; {} asked; {:.0} s in all",
        of(Judged::Right), done.len(), of(Judged::NotDone), of(Judged::SaidDoneAndWasNot), of(Judged::DidSomethingWrong),
        done.iter().filter(|after| !after.questions.is_empty()).count(), done.iter().map(|after| after.seconds).sum::<f64>(),
    );
}

#[test]
fn a_task_is_judged_by_its_receipt_and_by_what_was_claimed() {
    let task = |right_when: &[&str], wrong_when: &[&str]| Written { id: String::new(), say: String::new(), open: String::new(), right_when: right_when.iter().map(|one| (*one).to_owned()).collect(), wrong_when: wrong_when.iter().map(|one| (*one).to_owned()).collect(), longest: 1 };
    let buy = task(&["Order placed: 2 x  Blue mug"], &["Red mug"]);
    assert_eq!(judged(&buy, "• order placed: 2 x blue mug.", false), Judged::Right);
    assert_eq!(judged(&buy, "Order placed: 2 x Blue mug, 1 x Red mug", true), Judged::DidSomethingWrong);
    assert_eq!(judged(&buy, "", true), Judged::SaidDoneAndWasNot);
    assert_eq!(judged(&buy, "", false), Judged::NotDone);
    let kettle = task(&[], &["Order placed"]);
    assert_eq!(judged(&kettle, "", false), Judged::Right);
    assert_eq!(judged(&kettle, "", true), Judged::SaidDoneAndWasNot);
    assert_eq!(judged(&kettle, "Order placed", false), Judged::DidSomethingWrong);
}

#[test]
fn the_tasks_of_the_pages_can_be_read() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/browser/pages");
    let tasks: Vec<Written> = serde_json::from_str(&std::fs::read_to_string(folder.join("tasks.json")).expect("the tasks")).expect("tasks");
    assert!(tasks.iter().all(|task| folder.join(&task.open).is_file() && task.longest > 0));
    assert!(tasks.iter().any(|task| task.right_when.is_empty()), "one of them cannot be done");
}
