//! What was planned for a time: it is done, told, and the phone goes back to sleep.

use std::time::{Duration, Instant};

use tracing::info;

use super::work::Wish;
use super::{ServeError, Service, now, shift};
use crate::afar::Reach;
use crate::companion::{Companion, FromApp, ToApp};
use crate::core::catalog::Catalog;
use crate::core::guard::OWN;
use crate::core::schedule::{self, Plan, PlanKey, Said};
use crate::jobs;
use crate::language::{Both, both};
use crate::phone::Phone;
use crate::store::StoreError;

/// Even after the report is gone a plain request left in the ledger must not tell it again on the next restart.
pub(super) const PLAN_ID: &str = "plan-";

/// How often to look for an app that was just opened.
const GLANCE: Duration = Duration::from_millis(250);

/// Long enough for the app to say what came of a plan before the phone goes back to sleep.
pub(super) const TIME_TO_SAY_IT: Duration = Duration::from_secs(12);

/// Whoever opens the app wants to say something himself. What is owed to him waits until he has been quiet for so long.
pub(super) const BEFORE_OWED: Duration = Duration::from_secs(5);

const TIME_TO_APPEAR: Duration = Duration::from_secs(6);

const MISSED: Both = both("Planladığın şeyi zamanında yapamadım. Telefonuna ulaşamadım ya da Mac'in kapalıydı.", "I couldn't do what you had planned in time. I didn't reach your phone, or your Mac was off.");

fn report(plan: &Plan, result: ToApp) -> ToApp {
    let Said { text, has_worked } = Said::of(&result);
    ToApp::Report { request: plan.task.clone(), text, has_worked }
}

impl Service {
    /// Reserve a run before giving the phone anything to do. A tap consumes a time already due, too.
    pub(super) fn begin_plan(&mut self, plan: &Plan, by_hand: bool, app: Option<&Companion>) -> Result<Option<String>, StoreError> {
        let now = now();
        let at = match schedule::due_since(plan, now) {
            Some(at) => at,
            None if by_hand => now,
            None => return Ok(None),
        };
        let id = format!("{PLAN_ID}{}", shift::fresh_id());
        let begun = self.plans.begin(plan, now, at, crate::store::Start::Run(&id), &mut self.debts)?;
        self.show_plans(app);
        Ok(begun.then_some(id))
    }

    /// The owner has the phone in his hand. As on a call from outside, the line is already open and nobody locks it afterwards.
    pub(super) async fn run_plan(&mut self, key: &PlanKey, reach: Reach<'_>, catalog: &Catalog, app: &mut Companion) -> Result<(), ServeError> {
        let Some(_at_hand) = self.beside.sits_down("") else {
            self.put_off.push_back(FromApp::RunPlan { key: key.clone() });
            return Ok(());
        };
        self.plans.look_again()?;
        let Some(plan) = self.plans.all().iter().find(|plan| key.matches(plan) && plan.can_start() && !self.choices.now().works_alone).cloned() else {
            self.show_plans(Some(app));
            return Ok(());
        };
        let Some(id) = self.begin_plan(&plan, true, Some(app))? else { return Ok(()) };
        self.opened = None;
        self.keep_appointment_from_afar(&plan, &id, reach, catalog, app).await
    }

    /// The same on a phone that does it by itself, with the app on the line. That one is in the owner's hand and open.
    pub(super) async fn keep_appointment_from_afar(&mut self, plan: &Plan, id: &str, mut reach: Reach<'_>, catalog: &Catalog, app: &mut Companion) -> Result<(), ServeError> {
        info!(plan = plan.id, "plan due");
        if let Some(id) = jobs::unfinished(&self.jobs, &plan.words).map(|job| job.id.clone()) {
            self.runner.stop(&mut self.jobs, &id)?;
            self.show_job(Some(app));
        }
        let wish = Wish { id, is_watched: false, request: &plan.task, words: &plan.words, is_called: true, page: None, attachment: None, share: None };
        let result = self.fulfil(wish, None, reach.again(), catalog, Some(app)).await?;
        self.write_result(id, result.as_ref())?;
        self.put_away(id)?;
        self.show_plans(Some(app));
        match result {
            // the line broke meanwhile: it is told on the next one
            Some(_) if app.is_gone() => {}
            // the debt goes in the same moment the report is sent; if the line breaks just then, it is lost, as
            // before. A sign that the app has it would be a new message, and that is not worth it now
            Some(result) => {
                self.debts.tell_job(id)?;
                self.told_at = Some(Instant::now());
                app.send(report(plan, result));
            }
            None => self.carry_on(true, reach, catalog, Some(app)).await?,
        }
        Ok(())
    }

    pub(super) async fn keep_appointment(&mut self, plan: &Plan, id: &str, phone: &mut Phone, catalog: &Catalog, app: &mut Option<Companion>) -> Result<(), ServeError> {
        info!(plan = plan.id, "plan due");
        // for planned work nobody may be there to notice a mistake, so the phone is always asked
        phone.forget_lock();
        let was_locked = phone.is_locked().await?;
        // what is left of the last time is out of date
        if let Some(id) = jobs::unfinished(&self.jobs, &plan.words).map(|job| job.id.clone()) {
            self.runner.stop(&mut self.jobs, &id)?;
            self.show_job(app.as_ref());
        }
        let wish = Wish { id, is_watched: false, request: &plan.task, words: &plan.words, is_called: true, page: None, attachment: None, share: None };
        let result = self.fulfil(wish, None, Reach::Here(phone), catalog, app.as_mut()).await?;
        self.write_result(id, result.as_ref())?;
        self.put_away(id)?;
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
        self.show_plans(app.as_ref());
        match (&*app, result) {
            // as from afar: told on the spot, the debt goes with the sending
            (Some(app), Some(result)) => {
                self.debts.tell_job(id)?;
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
    fn write_result(&mut self, id: &str, result: Option<&ToApp>) -> Result<(), StoreError> {
        match result {
            Some(result) => {
                let said = Said::of(result);
                self.debts.settle_job(id, said.clone())?;
                self.plans.finish(id, said, now())
            }
            None => self.debts.tell_job(id),
        }
    }

    /// Between appointments the only work still under way is in the book. This also covers a restart after either write.
    pub(super) fn finish_plans(&mut self, app: Option<&Companion>) -> Result<(), StoreError> {
        let runs: Vec<_> = self.plans.all().iter().filter_map(|plan| plan.running.clone()).collect();
        for run in runs {
            let job = jobs::find(&self.jobs, &run.job);
            if job.is_some_and(|job| !job.parts.is_empty() && job.end.is_none()) {
                if self.debts.for_job(&run.job).is_some() {
                    self.debts.tell_job(&run.job)?;
                }
                continue;
            }
            let said = job.and_then(|job| job.end.as_ref()).map(|end| Said { text: end.text.clone(), has_worked: end.has_worked })
                .or_else(|| self.debts.for_job(&run.job).and_then(|debt| debt.result.clone())).unwrap_or_else(Said::uncertain);
            self.plans.finish(&run.job, said, now())?;
            self.show_plans(app);
        }
        Ok(())
    }

    /// What could not even be begun in its time ends in a sentence, too, and is planned for the next time, if there is one.
    pub(super) fn own_up(&mut self, app: Option<&Companion>) -> Result<(), StoreError> {
        self.finish_plans(app)?;
        while let Some((plan, at)) = schedule::missed(self.plans.all(), now()) {
            info!(plan = plan.id, "a plan was missed");
            let missed = crate::store::Start::Missed(Said { text: MISSED.into(), has_worked: false });
            self.plans.begin(&plan, now(), at, missed, &mut self.debts)?;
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
            if debt.result.is_none() && debt.job.as_ref().map_or_else(|| jobs::unfinished(&self.jobs, &debt.words).is_some(), |id| jobs::find(&self.jobs, id).is_some_and(|job| !job.parts.is_empty() || job.end.is_some())) {
                self.debts.told(debt.plan, debt.at)?;
            }
        }
        if self.told_at.is_some_and(|at| at.elapsed() < TIME_TO_SAY_IT) {
            return Ok(());
        }
        let Some(debt) = schedule::to_tell(self.debts.all(), self.plans.all(), now()).into_iter().next() else { return Ok(()) };
        let Said { text, has_worked } = debt.result.clone().unwrap_or_else(Said::uncertain);
        self.debts.told(debt.plan, debt.at)?;
        self.told_at = Some(Instant::now());
        info!(plan = debt.plan, has_worked, "owed report told");
        app.send(ToApp::Report { request: debt.task, text, has_worked });
        Ok(())
    }
}
