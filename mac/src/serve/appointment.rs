//! What was planned for a time: it is done, told, and the phone goes back to sleep.

use std::time::{Duration, Instant};

use tracing::info;

use super::work::Wish;
use super::{ServeError, Service, now, shift};
use crate::afar::Reach;
use crate::companion::{Companion, ToApp};
use crate::core::catalog::Catalog;
use crate::core::guard::OWN;
use crate::core::schedule::{self, Plan, Said};
use crate::jobs;
use crate::language::{Both, both};
use crate::phone::Phone;
use crate::store::StoreError;

/// How often to look for an app that was just opened.
const GLANCE: Duration = Duration::from_millis(250);

/// Long enough for the app to say what came of a plan before the phone goes back to sleep.
pub(super) const TIME_TO_SAY_IT: Duration = Duration::from_secs(12);

/// Whoever opens the app wants to say something himself. What is owed to him waits until he has been quiet for so long.
pub(super) const BEFORE_OWED: Duration = Duration::from_secs(5);

const TIME_TO_APPEAR: Duration = Duration::from_secs(6);

/// Begun, and it is not certain what became of it.
const NOT_CERTAIN: Both = both("Planladığın şeyi başlattım ama ne olduğunu bilmiyorum.", "I started what you had planned, but I don't know what came of it.");

const MISSED: Both = both("Planladığın şeyi zamanında yapamadım. Telefonuna ulaşamadım ya da Mac'in kapalıydı.", "I couldn't do what you had planned in time. I didn't reach your phone, or your Mac was off.");

/// What the owner hears of it.
fn said(result: &ToApp) -> Said {
    let (text, has_worked) = match result {
        // what was done and shows by itself has no words
        ToApp::Done { text } | ToApp::Answer { text } => (text.clone(), true),
        ToApp::Failed { text } if !text.is_empty() => (text.clone(), false),
        _ => (NOT_CERTAIN.into(), false),
    };
    Said { text, has_worked }
}

fn report(plan: &Plan, result: ToApp) -> ToApp {
    let Said { text, has_worked } = said(&result);
    ToApp::Report { request: plan.task.clone(), text, has_worked }
}

impl Service {
    /// The same on a phone that does it by itself, with the app on the line. That one is in the owner's hand and open.
    pub(super) async fn keep_appointment_from_afar(&mut self, plan: &Plan, mut reach: Reach<'_>, catalog: &Catalog, app: &mut Companion) -> Result<(), ServeError> {
        info!(plan = plan.id, "plan due");
        if let Some(id) = jobs::unfinished(&self.jobs, &plan.words).map(|job| job.id.clone()) {
            self.runner.stop(&mut self.jobs, &id)?;
            self.show_job(Some(app));
        }
        let id = shift::fresh_id();
        let wish = Wish { id: &id, is_watched: false, request: &plan.task, words: &plan.words, is_called: true, page: None, attachment: None, share: None };
        let result = self.fulfil(wish, None, reach.again(), catalog, Some(app)).await?;
        self.write_result(plan, result.as_ref())?;
        self.put_away(&id)?;
        match result {
            // the line broke meanwhile: it is told on the next one
            Some(_) if app.is_gone() => {}
            // the debt goes in the same moment the report is sent; if the line breaks just then, it is lost, as
            // before. A sign that the app has it would be a new message, and that is not worth it now
            Some(result) => {
                self.debts.told_latest(plan.id)?;
                self.told_at = Some(Instant::now());
                app.send(report(plan, result));
            }
            None => self.carry_on(true, reach, catalog, Some(app)).await?,
        }
        Ok(())
    }

    pub(super) async fn keep_appointment(&mut self, plan: &Plan, phone: &mut Phone, catalog: &Catalog, app: &mut Option<Companion>) -> Result<(), ServeError> {
        info!(plan = plan.id, "plan due");
        // for planned work nobody may be there to notice a mistake, so the phone is always asked
        phone.forget_lock();
        let was_locked = phone.is_locked().await?;
        // what is left of the last time is out of date
        if let Some(id) = jobs::unfinished(&self.jobs, &plan.words).map(|job| job.id.clone()) {
            self.runner.stop(&mut self.jobs, &id)?;
            self.show_job(app.as_ref());
        }
        let id = shift::fresh_id();
        let wish = Wish { id: &id, is_watched: false, request: &plan.task, words: &plan.words, is_called: true, page: None, attachment: None, share: None };
        let result = self.fulfil(wish, None, Reach::Here(phone), catalog, app.as_mut()).await?;
        self.write_result(plan, result.as_ref())?;
        self.put_away(&id)?;
        // the line broke meanwhile, so the app is looked for anew
        if app.as_ref().is_some_and(Companion::is_gone) {
            *app = None;
        }
        let is_left_to_him = result.is_none();
        if is_left_to_him {
            self.carry_on(false, Reach::Here(phone), catalog, app.as_mut()).await?;
        }
        // the owner hears of it from the app, which has to be in front to speak; a locked phone shows it to nobody
        if !phone.is_locked().await? {
            phone.open(OWN, None).await?;
            let start = Instant::now();
            while app.is_none() && start.elapsed() < TIME_TO_APPEAR {
                tokio::time::sleep(GLANCE).await;
                *app = self.find_app(phone).await?;
            }
        }
        match (&*app, result) {
            // as from afar: told on the spot, the debt goes with the sending
            (Some(app), Some(result)) => {
                self.debts.told_latest(plan.id)?;
                self.told_at = Some(Instant::now());
                app.send(report(plan, result));
            }
            (Some(_), None) => self.carry_on(true, Reach::Here(phone), catalog, app.as_mut()).await?,
            // nobody to tell: the debt stands until the app is there again
            (None, _) => {}
        }
        if was_locked && !phone.ask_whether_locked().await? {
            if self.beside.is_empty() {
                tokio::time::sleep(TIME_TO_SAY_IT).await;
                phone.lock().await?;
            } else {
                // others need it open. It is locked as after a job, once they are done
                self.opened = Some(Instant::now());
            }
        }
        // our app covers the page by now, or the phone is locked again: he is brought there when he comes
        if is_left_to_him {
            self.runner.make_way(&mut self.jobs)?;
            self.runner.step_aside(now());
        }
        Ok(())
    }

    /// What became of a plan is written to its debt as soon as it is known. A plan that became a job is told by the
    /// job, so its debt goes when the job has it.
    fn write_result(&mut self, plan: &Plan, result: Option<&ToApp>) -> Result<(), StoreError> {
        match result {
            Some(result) => self.debts.settle(plan.id, said(result)),
            None => self.debts.told_latest(plan.id),
        }
    }

    /// What could not even be begun in its time ends in a sentence, too, and is planned for the next time, if there is one.
    pub(super) fn own_up(&mut self, app: Option<&Companion>) -> Result<(), StoreError> {
        while let Some((plan, at)) = schedule::missed(self.plans.all(), now()) {
            info!(plan = plan.id, "a plan was missed");
            self.plans.begin(&plan, now(), || {
                self.debts.owe(&plan, at)?;
                self.debts.settle(plan.id, Said { text: MISSED.into(), has_worked: false })
            })?;
            self.show_plans(app);
        }
        Ok(())
    }

    /// Tells what is owed, oldest first and one at a time, when the app is there and nothing else is being said.
    /// The debt goes in the same moment the report is sent, as on the spot.
    pub(super) fn tell_owed(&mut self, app: Option<&Companion>) -> Result<(), ServeError> {
        let Some(app) = app else { return Ok(()) };
        self.debts.keep(now())?;
        // a plan that became a job is told by the job; if the service ended before its debt could go, it goes now
        for debt in schedule::to_tell(self.debts.all(), self.plans.all(), now()) {
            if debt.result.is_none() && jobs::unfinished(&self.jobs, &debt.words).is_some() {
                self.debts.told(debt.plan, debt.at)?;
            }
        }
        if self.told_at.is_some_and(|at| at.elapsed() < TIME_TO_SAY_IT) {
            return Ok(());
        }
        let Some(debt) = schedule::to_tell(self.debts.all(), self.plans.all(), now()).into_iter().next() else { return Ok(()) };
        let Said { text, has_worked } = debt.result.clone().unwrap_or_else(|| Said { text: NOT_CERTAIN.into(), has_worked: false });
        self.debts.told(debt.plan, debt.at)?;
        self.told_at = Some(Instant::now());
        info!(plan = debt.plan, has_worked, "owed report told");
        app.send(ToApp::Report { request: debt.task, text, has_worked });
        Ok(())
    }
}
