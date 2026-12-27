//! What was planned for a time: it is done, told, and the phone goes back to sleep.

use std::time::{Duration, Instant};

use tracing::info;

use super::work::Wish;
use super::{APP, ServeError, Service, now, shift};
use crate::afar::Reach;
use crate::companion::{Companion, ToApp};
use crate::core::catalog::Catalog;
use crate::core::schedule::Plan;
use crate::jobs;
use crate::phone::Phone;

/// How often to look for an app that was just opened.
const GLANCE: Duration = Duration::from_millis(250);

/// Long enough for the app to say what came of a plan before the phone goes back to sleep.
pub(super) const TIME_TO_SAY_IT: Duration = Duration::from_secs(12);

const TIME_TO_APPEAR: Duration = Duration::from_secs(6);

/// What the owner hears of it.
fn report(plan: &Plan, result: ToApp) -> ToApp {
    let (text, has_worked) = match result {
        ToApp::Done { text } | ToApp::Answer { text } => (text, true),
        ToApp::Failed { text } => (text, false),
        _ => (String::new(), false),
    };
    ToApp::Report { request: plan.task.clone(), text, has_worked }
}

impl Service {
    /// The same on a phone that does it by itself, with the app on the line. That one is in the owner's hand and open.
    pub(super) async fn keep_appointment_from_afar(&mut self, plan: &Plan, mut reach: Reach<'_>, catalog: &Catalog, app: &mut Companion) -> Result<(), ServeError> {
        info!(plan = plan.id, "plan due");
        if let Some(id) = jobs::unfinished(&self.jobs, &plan.words, true).map(|job| job.id.clone()) {
            self.runner.stop(&mut self.jobs, &id)?;
            self.show_job(Some(app));
        }
        let id = shift::fresh_id();
        let wish = Wish { id: &id, is_watched: false, request: &plan.task, words: &plan.words, is_called: true, is_new_talk: true, page: None, opened: None, share: None };
        let result = self.fulfil(wish, None, reach.again(), catalog, Some(app)).await?;
        self.put_away(&id)?;
        match result {
            Some(result) => app.send(report(plan, result)),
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
        if let Some(id) = jobs::unfinished(&self.jobs, &plan.words, true).map(|job| job.id.clone()) {
            self.runner.stop(&mut self.jobs, &id)?;
            self.show_job(app.as_ref());
        }
        let id = shift::fresh_id();
        let wish = Wish { id: &id, is_watched: false, request: &plan.task, words: &plan.words, is_called: true, is_new_talk: true, page: None, opened: None, share: None };
        let result = self.fulfil(wish, None, Reach::Here(phone), catalog, app.as_mut()).await?;
        self.put_away(&id)?;
        let is_left_to_him = result.is_none();
        if is_left_to_him {
            self.carry_on(false, Reach::Here(phone), catalog, app.as_mut()).await?;
        }
        // the owner hears of it from the app, which has to be in front to speak; a locked phone shows it to nobody
        if !phone.is_locked().await? {
            phone.open(APP, None).await?;
            let start = Instant::now();
            while app.is_none() && start.elapsed() < TIME_TO_APPEAR {
                tokio::time::sleep(GLANCE).await;
                *app = self.find_app(phone).await?;
            }
        }
        match (&*app, result) {
            (Some(app), Some(result)) => app.send(report(plan, result)),
            (Some(_), None) => self.carry_on(true, Reach::Here(phone), catalog, app.as_mut()).await?,
            (None, _) => {}
        }
        if was_locked && !phone.ask_whether_locked().await? {
            tokio::time::sleep(TIME_TO_SAY_IT).await;
            phone.lock().await?;
        }
        // our app covers the page by now, or the phone is locked again: he is brought there when he comes
        if is_left_to_him {
            self.runner.make_way(&mut self.jobs)?;
            self.runner.step_aside(now());
        }
        Ok(())
    }
}
