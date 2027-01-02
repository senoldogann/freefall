//! The app on the phone: finding it, and telling it what the owner is to see.

use tokio::net::TcpStream;
use tracing::{info, warn};

use super::beside;
use super::farewell::Joining;
use super::{BROKE_OFF, ServeError, Service};
use crate::agent::{AgentError, Outcome, Report};
use crate::bell::Place;
use crate::companion::{self, Companion, Missing, PlanLine, ToApp};
use crate::core::guard::OWN;
use crate::core::schedule::{self, Plan};
use crate::language::{Both, both};
use crate::phone::{Phone, PhoneError};
use crate::store;

/// He may have taken this Mac off the phone's list himself, so it is not put there again without him.
const FORGOTTEN: Both = both(
    "iPhone bu Mac'i artık tanımıyor, evin dışından bağlanamam. iPhone'u kabloyla bağla ve Mac'te Freefall'u yeniden tanıt: freefall introduce",
    "Your iPhone no longer knows this Mac, so I can't reach it away from home. Connect the iPhone with a cable and introduce the Mac again: freefall introduce",
);

impl Service {
    /// The app on the phone, if it is running and is what it says it is.
    pub(super) async fn find_app(&mut self, phone: &mut Phone) -> Result<Option<Companion>, PhoneError> {
        match Companion::connect(phone, &self.pairing, self.beside.sorts()).await {
            Ok(app) => {
                info!("app connected");
                self.welcome(&app).await;
                self.runner.wake();
                return Ok(Some(app));
            }
            Err(Missing::Absent) => {}
            Err(Missing::Unpaired) if self.is_paired => {}
            Err(Missing::Unpaired) => {
                info!("introducing this Mac to the app");
                self.is_paired = true;
                phone.open(OWN, Some(&companion::pairing_link(self.pairing.key()))).await?;
            }
            Err(Missing::Stranger) => warn!("something on the phone answers in the app's place"),
            // These have their own diagnostic from the floor check.
            Err(Missing::LegacyRefused | Missing::FloorUnavailable) => {}
            Err(Missing::HungUp) => info!("the app hung up while they greeted each other"),
        }
        Ok(None)
    }

    /// The app that has called, if it is what it says it is.
    pub(super) async fn answer(&mut self, line: TcpStream) -> Option<Companion> {
        info!("the app calls, and nobody finds it on the phone");
        let app = Companion::answer(line, &self.pairing, self.beside.sorts()).await.inspect_err(|missing| info!(?missing, "app call admission ended")).ok()?;
        self.welcome(&app).await;
        Some(app)
    }

    /// Tells an app that has just proved itself everything it shows.
    pub(super) async fn welcome(&mut self, app: &Companion) {
        self.rang = None;
        self.called = None;
        // whatever another line was told, nobody answers it on this one
        (self.is_letting_go, self.joining) = (false, Joining::default());
        self.is_paired = true;
        self.wanted = self.wanted.called();
        self.let_in(app);
        // first what he may be waiting for: what is remembered is long, and the way may be slow
        self.tell_last(Some(app));
        self.show_job(Some(app));
        self.show_plans(Some(app));
        self.show_notices(Some(app));
        self.show_brains(Some(app));
        self.show_memory(Some(app));
        self.show_bell(Some(app)).await;
        match store::introduction(&self.udid) {
            Ok(Some(record)) => app.introduce(&record),
            Ok(None) => {}
            Err(error) => warn!(%error, "the app is not told what lets this Mac in"),
        }
    }

    /// From now on this app hears what the requests beside tell, and it may have as many open as are done at once.
    pub(super) fn let_in(&mut self, app: &Companion) {
        // where the phone does everything by itself it does one thing after the other
        let at_once = app.keeps_jobs.then_some(if self.is_afar { 1 } else { beside::MOST });
        self.beside.is_heard_by(app.sayer_as_long_as_it_lasts(), app.orders(), at_once);
        if let Some(count) = at_once {
            app.send(ToApp::AtOnce { count, takes_attachments: true });
        }
    }

    /// Tells the app where to ring.
    pub(super) async fn show_bell(&self, app: Option<&Companion>) {
        if let (Some(app), Some(phone)) = (app, self.way.address())
            && let Some(Place { own, .. }) = Place::towards(phone).await
        {
            app.send(companion::bell(self.pairing.key(), own));
        }
    }

    pub(super) fn show_plans(&self, app: Option<&Companion>) {
        let line = |plan: &Plan| PlanLine { id: plan.id, when: schedule::for_owner(&plan.when), task: plan.task.clone(), watch: plan.when.watch() };
        if let Some(app) = app {
            app.send(ToApp::Plans { plans: self.plans.all().iter().map(line).collect() });
        }
    }

    pub(super) fn show_notices(&self, app: Option<&Companion>) {
        if let Some(app) = app {
            let forgotten = self.way.is_unknown().then(|| FORGOTTEN.into());
            app.send(ToApp::Notices { notices: self.notices().into_iter().chain(forgotten).collect() });
        }
    }

    pub(super) fn show_brains(&self, app: Option<&Companion>) {
        if let Some(app) = app {
            app.send(ToApp::Brains { page: self.brains.page() });
        }
    }

    /// What the app is told about how it went.
    pub(super) fn told(&mut self, outcome: Result<Report, AgentError>) -> Result<ToApp, ServeError> {
        Ok(match outcome.map(|report| report.outcome) {
            Ok(Outcome::Done(text)) => ToApp::Done { text },
            Ok(Outcome::Answer(text)) => ToApp::Answer { text },
            Ok(Outcome::Failed(text)) => ToApp::Failed { text },
            Ok(Outcome::Stopped) => ToApp::Failed { text: say!("Durdurdum.", "Stopped.") },
            // these have become jobs
            Ok(Outcome::Parts(_) | Outcome::Needs(_)) => ToApp::Failed { text: BROKE_OFF.into() },
            Err(AgentError::Brain(error)) => {
                warn!(%error, "whoever thinks failed");
                let text = self.why_silent(&error);
                self.ask_anew();
                ToApp::Failed { text }
            }
            Err(error) => {
                warn!(%error, "task broke off");
                ToApp::Failed { text: BROKE_OFF.into() }
            }
        })
    }
}
