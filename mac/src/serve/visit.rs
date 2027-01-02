//! What another program of this Mac asks for, on the service's side (`crate::programs`).

use std::time::{Duration, Instant};

use super::{BROKE_OFF, ServeError, Service, now};
use crate::brain::Brain;
use crate::companion::Companion;
use crate::core::catalog::Catalog;
use crate::core::guard::OWN;
use crate::core::prompt;
use crate::phone::Phone;
use crate::programs::{self, Call, Came, Circumstances, Desk, Line, Told};
use crate::store;

/// How often to look for the app, and for how long, after it was opened.
const GLANCE: Duration = Duration::from_millis(250);
const TIME_TO_APPEAR: Duration = Duration::from_secs(6);

impl Service {
    /// What stands in the way, as far as this Mac knows by itself. Whether the phone is locked, whether he is speaking and what is on the
    /// screen is for the caller to say: until then it counts as locked.
    pub(super) fn circumstances(&self, call: &Call) -> Result<Circumstances<'static>, ServeError> {
        let is_waiting_for_him = self.runner.open_call(&self.jobs).is_some();
        Ok(Circumstances {
            is_on: store::agents_are_on()?,
            is_busy: !self.put_off.is_empty() || is_waiting_for_him || self.has_work(true) || self.needs_the_phone() || !self.beside.is_empty(),
            is_locked: true,
            is_about_memory: self.keeper.command(&call.asked.text, now().date()).is_some(),
            on_screen: &[],
        })
    }

    pub(super) async fn visit(&mut self, call: Call, phone: &mut Phone, catalog: &Catalog, app: &mut Option<Companion>) -> Result<(), ServeError> {
        let begun = Instant::now();
        let result = self.receive(&call, phone, catalog, app).await;
        // what was opened for it is not his habit
        self.keeper.worked(begun);
        if app.as_ref().is_some_and(Companion::is_gone) {
            *app = None;
        }
        if result.is_err() {
            // whoever asked may have gone
            let _ = call.tell.send(Told::not_done(BROKE_OFF.into()));
        }
        result
    }

    async fn receive(&mut self, call: &Call, phone: &mut Phone, catalog: &Catalog, app: &mut Option<Companion>) -> Result<(), ServeError> {
        // he is to see it, and only an app that is in front can begin to show it
        phone.open(OWN, None).await?;
        let opened = Instant::now();
        while app.is_none() && opened.elapsed() < TIME_TO_APPEAR {
            tokio::time::sleep(GLANCE).await;
            *app = self.find_app(phone).await?;
        }
        let Some(app) = app.as_mut().filter(|app| app.shows_visitors) else {
            let _ = call.tell.send(Told::not_done(programs::NO_APP.into()));
            return Ok(());
        };
        if !phone.eyes().is_open() {
            phone.reopen_eyes().await?;
        }
        // a conversation of its own: it hears nothing of his, and he goes on with none of it. Nor is it thought about as much as what he asks for himself
        let mut brain = Brain::start(&self.talk.thinker, prompt::system());
        // how much of the plan is used is the one thing that goes over, and back
        brain.keep_allowance(self.talk.current.allowance());
        let (say, orders) = (app.sayer(), app.orders());
        let desk = Desk { catalog, layouts: &mut self.layouts, jobs: &mut self.jobs, atlas: self.keeper.maps.now(), searcher: self.talk.searcher.as_mut() };
        let line = Line { incoming: app.incoming.of_one(), say: &say, orders, put_off: &mut self.put_off };
        let (id, outcome) = programs::carry_out(&call.asked, call.tell.closed(), phone, &mut brain, desk, line).await?;
        self.talk.current.keep_allowance(brain.allowance());
        let came = match outcome {
            Ok(came) => came,
            // why it broke off is for him
            Err(error) => Came { app: self.told(Err(error))?, program: Told::not_done(programs::NOT_DONE.into()) },
        };
        let _ = call.tell.send(came.program);
        say(&id, came.app);
        Ok(())
    }
}
