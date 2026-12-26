//! The app on the phone: finding it, and telling it what the owner is to see.

use base64::Engine as _;
use idevice::ReadWrite;
use tracing::{info, warn};

use super::{APP, BROKE_OFF, ServeError, Service};
use crate::agent::{AgentError, Outcome, Report};
use crate::bell::Place;
use crate::companion::{self, Companion, Missing, PlanLine, ToApp};
use crate::core::schedule::{self, Plan};
use crate::phone::{Phone, PhoneError};
use crate::store;

impl Service {
    /// The app on the phone, if it is running and is what it says it is.
    pub(super) async fn find_app(&mut self, phone: &mut Phone) -> Result<Option<Companion>, PhoneError> {
        match Companion::connect(phone, &self.key).await {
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
                phone.open(APP, Some(&companion::pairing_link(&self.key))).await?;
            }
            Err(Missing::Stranger) => warn!("something on the phone answers in the app's place"),
            Err(Missing::HungUp) => info!("the app hung up while they greeted each other"),
        }
        Ok(None)
    }

    /// The app that has called, if it is what it says it is.
    pub(super) async fn answer(&mut self, line: Box<dyn ReadWrite>) -> Option<Companion> {
        info!("the app calls, and nobody finds it on the phone");
        let app = Companion::answer_stream(line, &self.key).await.inspect_err(|missing| info!(?missing, "whoever called has nothing to say")).ok()?;
        self.welcome(&app).await;
        Some(app)
    }

    /// Tells an app that has just proved itself everything it shows.
    pub(super) async fn welcome(&mut self, app: &Companion) {
        self.rang = None;
        self.called = None;
        self.is_paired = true;
        // first what he may be waiting for: what is remembered is long, and the way may be slow
        self.tell_last(Some(app));
        self.show_job(Some(app));
        self.show_plans(Some(app));
        self.show_notices(Some(app));
        self.show_brains(Some(app));
        self.show_memory(Some(app));
        self.show_bell(Some(app)).await;
        if let Some(url) = self.funnel.url() {
            app.send(ToApp::Funnel { url: url.to_owned() });
        }
        if !app.has_introduction()
            && let Some(record) = store::introduction(&self.udid)
        {
            app.send(ToApp::Introduction { record: base64::engine::general_purpose::STANDARD.encode(record) });
        }
    }

    /// Tells the app where to ring.
    pub(super) async fn show_bell(&self, app: Option<&Companion>) {
        if let (Some(app), Some(phone)) = (app, self.way.address())
            && let Some(Place { own, .. }) = Place::towards(phone).await
        {
            app.send(ToApp::Bell { address: own });
        }
    }

    pub(super) fn show_plans(&self, app: Option<&Companion>) {
        let line = |plan: &Plan| PlanLine { id: plan.id, when: schedule::in_turkish(&plan.when), task: plan.task.clone() };
        if let Some(app) = app {
            app.send(ToApp::Plans { plans: self.plans.all().iter().map(line).collect() });
        }
    }

    pub(super) fn show_notices(&self, app: Option<&Companion>) {
        if let Some(app) = app {
            app.send(ToApp::Notices { notices: self.notices() });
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
            Ok(Outcome::Stopped) => ToApp::Failed { text: "Durdurdum.".into() },
            // these have become jobs
            Ok(Outcome::Parts(_) | Outcome::Needs(_)) => ToApp::Failed { text: BROKE_OFF.to_owned() },
            Err(AgentError::Brain(error)) => {
                warn!(%error, "whoever thinks failed");
                let text = self.why_silent(&error);
                self.ask_anew();
                ToApp::Failed { text }
            }
            Err(error) => {
                warn!(%error, "task broke off");
                ToApp::Failed { text: BROKE_OFF.to_owned() }
            }
        })
    }
}
