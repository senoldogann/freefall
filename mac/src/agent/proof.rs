//! Looks whether something was done: leaves the app, opens it again and reads. Code does that alone as long as it finds the
//! place. If not, Claude leads there, but what counts is always what code reads.

use std::time::Duration;

use tokio::time::Instant;

use super::{Agent, AgentError, Event, HOME_SCREEN, LONGEST_SEARCH, MOST_PAGES, Outcome, QUIET, QUIET_SCROLL, Report, Stop, Task};
use crate::ax::Act;
use crate::core::action::Direction;
use crate::core::catalog::Catalog;
use crate::core::guard;
use crate::core::job::Job;
use crate::core::ledger::State;
use crate::core::proof;
use crate::core::screen::{Item, Role, Screen};
use crate::phone::Spot;
use crate::ports::{Device, Mind};

/// What shows that something was done.
pub struct Proof {
    app: String,
    /// What was to be done, for whoever leads there.
    goal: String,
    /// Can be read there now, the name of the thing first.
    there: Vec<String>,
    /// Cannot be read there any more.
    gone: Vec<String>,
    /// The heading of the page on which the thing stood before. Empty if nobody can be sure where it was.
    place: String,
    /// Nothing was to be sent, so that what stands in the fields of the thing itself counts as well.
    is_kept: bool,
    /// The phone took the press. If not, it takes more to show that something came of it.
    is_pressed: bool,
}

/// How many pages an app may be away from its list.
const MOST_BACK: usize = 4;
/// Whoever does not find the place after this many looks does not find it.
const MOST_LOOKS: usize = 4;

impl Proof {
    /// `None` if the job has no such part.
    pub fn of(job: &Job, number: usize) -> Option<Self> {
        let part = job.part(number)?;
        let (there, gone) = job.proof(number);
        let last = job.traces(number).into_iter().rfind(|entry| entry.step.is_final);
        // hours after a break the app may have opened another list under the same heading
        let pressed = last.filter(|entry| entry.state == State::Pressed);
        let place = pressed.map(|entry| if entry.listed_on.is_empty() { entry.step.about.clone() } else { entry.listed_on.clone() }).unwrap_or_default();
        Some(Self { app: part.app.clone(), goal: job.fill(&part.goal), there, gone, place, is_kept: last.is_none(), is_pressed: pressed.is_some() })
    }

    /// What Claude is asked if code does not find the place.
    pub fn request(&self) -> String {
        let listed = |texts: &[String]| texts.iter().map(|text| format!("\"{text}\"")).collect::<Vec<_>>().join(" and ");
        let end = if self.there.is_empty() {
            format!("where {} would stand if it were still there, and write done as soon as that page is open. If you see it there, write fail.", listed(&self.gone))
        } else {
            format!(
                "that shows whether it is true; {} may stand there. Then write answer \"words\" with the words on the page that show that it was done, copied letter by letter. If the page shows that it was not done, or you do not find it at once, write fail.",
                listed(&self.there)
            )
        };
        format!("only look and change nothing. Somebody says that this was done: \"{}\". Lead {} to the page {end}", self.goal, self.app)
    }

    fn is_seen(&self, screen: &Screen, is_opened: bool) -> bool {
        let reads = if self.is_kept && is_opened { proof::holds } else { proof::shows };
        let is_about_it = self.is_pressed || is_opened || proof::is_together(screen, &self.there);
        is_about_it && !self.there.is_empty() && self.there.iter().all(|text| reads(screen, text)) && !self.gone.iter().any(|text| proof::holds(screen, text))
    }

    /// Whether somebody who was led there has read it on the page. Something of what was expected has to be there, too.
    fn is_quoted(&self, screen: &Screen, quote: &str) -> bool {
        proof::is_quote(screen, quote, self.is_kept) && self.there.iter().any(|text| proof::holds(screen, text)) && !self.gone.iter().any(|text| proof::holds(screen, text))
    }
}

impl<'a, D: Device, M: Mind> Agent<'a, D, M> {
    /// The outcome is `Done` if the proof was read, and `Failed` if not. The task should allow no changes.
    pub async fn prove(phone: &'a mut D, brain: &mut M, catalog: &'a Catalog, task: Task<'a, M>, proof: &Proof, notify: &'a (dyn Fn(Event) + Sync)) -> Result<Report, AgentError> {
        let mut agent = Self::new(phone, catalog, task, Screen::default(), notify);
        let is_found = match agent.look_for(proof).await {
            Err(Stop::Broken(error)) => return Err(error),
            result => result.unwrap_or(false),
        };
        if is_found {
            return Ok(agent.report(Outcome::Done(String::new()), 0, false));
        }
        agent.rest().await?;
        agent.calls = MOST_LOOKS;
        let report = agent.solve(brain, false).await?;
        agent.rest().await?;
        let is_so = match &report.outcome {
            Outcome::Done(_) | Outcome::Answer(_) if proof.there.is_empty() => match agent.is_nowhere(&proof.gone).await {
                Err(Stop::Broken(error)) => return Err(error),
                result => result.unwrap_or(false),
            },
            Outcome::Answer(quote) => proof.is_seen(&agent.now, true) || proof.is_quoted(&agent.now, quote),
            Outcome::Done(_) => proof.is_seen(&agent.now, true),
            _ => false,
        };
        Ok(Report { outcome: if is_so { Outcome::Done(String::new()) } else { Outcome::Failed("not seen".into()) }, ..report })
    }

    async fn look_for(&mut self, proof: &Proof) -> Result<bool, Stop> {
        self.phone.let_go();
        // a page that was only left open shows what it showed before, whether that was kept or not
        let process = self.phone.open(HOME_SCREEN, None).await?;
        self.arrive(process).await;
        self.now = self.glance().await?;
        self.open(&proof.app, None).await?;
        self.rest().await?;
        let Some(name) = proof.there.first() else {
            // that something is missing means nothing on another page than the one it stood on
            let is_there = !proof.place.is_empty() && self.now.items.iter().any(|item| item.role == Role::Title && item.label == proof.place);
            return Ok(is_there && self.is_nowhere(&proof.gone).await?);
        };
        for _ in 0..=MOST_BACK {
            if proof.is_seen(&self.now, false) || self.opens_to(name, proof).await? {
                return Ok(true);
            }
            if !self.back().await? {
                break;
            }
            self.rest().await?;
        }
        let start = Instant::now();
        let mut pages = 0;
        while pages < MOST_PAGES && start.elapsed() < LONGEST_SEARCH && self.scroll(Direction::Down, pages == 0).await? {
            pages += 1;
            self.rest().await?;
            if proof.is_seen(&self.now, false) || self.opens_to(name, proof).await? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Opens the thing by its name, where there is a row for it, and reads the rest inside.
    async fn opens_to(&mut self, name: &str, proof: &Proof) -> Result<bool, Stop> {
        let leads_on = |item: &&Item| {
            let is_quiet = guard::risk_of_item(item, &self.now).is_none() && !guard::is_closed(&self.now);
            is_quiet && item.is_enabled && !item.is_selected && !item.role.is_passive() && !item.role.takes_text() && !item.role.takes_value()
        };
        let one = |item: &Item| Screen { items: vec![item.clone()], ..Screen::default() };
        let Some(row) = self.now.items.iter().filter(leads_on).find(|item| proof::shows(&one(item), name)).cloned() else { return Ok(false) };
        self.act(row.object, Act::Press).await?;
        if !self.stir(QUIET).await? {
            return Ok(false);
        }
        self.rest().await?;
        if proof.is_seen(&self.now, true) {
            return Ok(true);
        }
        self.back().await?;
        self.rest().await?;
        Ok(false)
    }

    /// Whether none of these stands on the page, from its top to its end. A reading can lack something that is there, so
    /// every part of the page is read twice, and without having seen the end nobody can know.
    async fn is_nowhere(&mut self, texts: &[String]) -> Result<bool, Stop> {
        // iOS scrolls to the top when the status bar is touched
        self.phone.touch(Spot { x: 0.25, y: 0.012 }, Duration::ZERO).await?;
        self.stir(QUIET_SCROLL).await?;
        for page in 0..MOST_PAGES {
            for _ in 0..2 {
                self.rest().await?;
                if texts.iter().any(|text| proof::holds(&self.now, text)) {
                    return Ok(false);
                }
            }
            if !self.scroll(Direction::Down, page == 0).await? {
                return Ok(true);
            }
        }
        Ok(false)
    }
}
