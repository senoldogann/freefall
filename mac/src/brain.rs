//! Who thinks for Freefall: Claude, through Claude Code, or whomever the owner chose in its place. Nobody who sees a screen has any
//! tools: whatever it says, they can only answer with text.

mod chat;
mod claude;
#[cfg(feature = "direct")]
mod direct;
#[cfg(feature = "direct")]
mod price;
#[cfg(feature = "direct")]
mod purse;

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use tokio::sync::watch;
use tracing::warn;

use crate::core::account::Allowance;
#[cfg(feature = "direct")]
use crate::core::provider::Provider;
use crate::core::provider::{Choice, Effort, Secret, Trouble};

pub use chat::{Endpoint, models};
#[cfg(feature = "direct")]
pub use chat::offered;
pub use claude::{claudes, sign_in};
#[cfg(feature = "direct")]
pub use direct::Place;
#[cfg(feature = "direct")]
pub use purse::{Count, DOLLAR, Limits, Purse, Till};

/// A model that thinks still sends signs of life; without any for this long it will not answer any more.
const SILENCE: Duration = Duration::from_secs(25);
/// The Claude that a key is tried with.
const CHEAPEST: &str = "claude-haiku-5-5";

#[derive(Debug, thiserror::Error)]
pub enum BrainError {
    #[error("claude could not be started: {0}")]
    Start(std::io::Error),
    #[error("the model stopped before answering: {0}")]
    Stopped(String),
    /// Whoever searches has said so.
    #[error("this is about somebody the owner knows or about his own things, and nobody looks that up")]
    PrivateQuestion,
    #[error("the model cannot see the attachment")]
    Unseen,
    /// It answered, and was not done when it had said as much as it may.
    #[error("the answer was cut off")]
    CutOff,
    #[error("the model went silent")]
    Silent,
    #[error("the model reported an error: {0}")]
    Refused(String),
    /// The body stays in memory for what reads it; the log keeps the kind and the status, never the provider's words,
    /// which may name the owner's account.
    #[error("the provider answered with status {status} ({})", trouble.kind())]
    Status { status: u16, body: String, trouble: Trouble },
    #[error("claude would have to be paid for ({0}), so it is not used")]
    Costs(String),
    /// A limit of ours, set by whoever asks. The question was not sent, or its answer had to end.
    #[cfg(feature = "direct")]
    #[error("the money for this {} is used up", .0.name())]
    Spent(crate::core::provider::Span),
    /// Nothing is paid for that nobody could count.
    #[cfg(feature = "direct")]
    #[error("what was spent cannot be kept, so nothing is asked")]
    NotKept,
}

impl BrainError {
    pub fn trouble(&self) -> Trouble {
        match self {
            Self::Status { trouble, .. } => trouble.clone(),
            Self::Costs(_) => Trouble::Costs,
            Self::Start(_) => Trouble::Absent,
            Self::PrivateQuestion | Self::Unseen => Trouble::Declined,
            #[cfg(feature = "direct")]
            Self::Spent(span) => Trouble::Spent(*span),
            #[cfg(feature = "direct")]
            Self::NotKept => Trouble::NotKept,
            Self::Refused(why) if crate::core::provider::is_declined(why) => Trouble::Declined,
            Self::Stopped(_) | Self::CutOff | Self::Silent | Self::Refused(_) => Trouble::Unreachable,
        }
    }
}

/// Who is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Thinker {
    /// Without a key on the owner's plan. `effort`: `None` for one that cannot be told how much to think.
    Claude { model: String, key: Option<Secret>, effort: Option<Effort> },
    /// The same Claude without Claude Code, for a phone that works by itself. It is paid for by use, so nobody asks without a purse.
    #[cfg(feature = "direct")]
    Direct { model: String, key: Secret, place: Place, effort: Effort, purse: Purse },
    Other(Endpoint),
    /// The same out of a purse: by what the provider says that an answer has cost, or by an estimate.
    #[cfg(feature = "direct")]
    Metered(Endpoint, Purse, Provider),
}

impl Thinker {
    /// The owner's plan with this Claude.
    pub fn plan(model: &str) -> Self {
        Self::Claude { model: model.to_owned(), key: None, effort: Some(Effort::Low) }
    }

    /// Whoever does what the owner asks for, and thinks about it as much as he has chosen. Everything beside that is for `quick` or `with_claude`.
    pub fn new(choice: &Choice, key: Option<Secret>) -> Self {
        let (model, effort) = (choice.model.clone(), choice.takes_effort.then_some(choice.effort));
        match choice.provider.base() {
            None => Self::Claude { model, key, effort },
            Some(base) => Self::Other(Endpoint { base: base.to_owned(), key, model, effort }),
        }
    }

    /// The same with little thought, however much the owner has chosen. Whoever judges, listens or learns would hold up every step otherwise.
    pub fn quick(&self) -> Self {
        let little = |effort: &mut Option<Effort>| *effort = effort.map(|effort| effort.min(Effort::Low));
        let mut quick = self.clone();
        match &mut quick {
            Self::Claude { effort, .. } => little(effort),
            #[cfg(feature = "direct")]
            Self::Direct { effort, .. } => *effort = (*effort).min(Effort::Low),
            Self::Other(endpoint) => little(&mut endpoint.effort),
            #[cfg(feature = "direct")]
            Self::Metered(endpoint, ..) => little(&mut endpoint.effort),
        }
        quick
    }

    /// For work whose instructions were tried with one Claude only: the same account, but that model, and as quick as they were tried. Of another provider
    /// there is only the model the owner chose.
    pub fn with_claude(&self, model: &str) -> Self {
        match self {
            Self::Claude { key, .. } => Self::Claude { model: model.to_owned(), key: key.clone(), effort: Some(Effort::Low) },
            #[cfg(feature = "direct")]
            Self::Direct { key, place, purse, .. } => Self::Direct { model: model.to_owned(), key: key.clone(), place: *place, effort: Effort::Low, purse: purse.clone() },
            Self::Other(_) => self.quick(),
            #[cfg(feature = "direct")]
            Self::Metered(..) => self.quick(),
        }
    }

    pub fn is_claude(&self) -> bool {
        match self {
            Self::Claude { .. } => true,
            #[cfg(feature = "direct")]
            Self::Direct { .. } => true,
            #[cfg(feature = "direct")]
            Self::Metered(..) => false,
            Self::Other(_) => false,
        }
    }
}

/// One talk with whoever thinks.
pub enum Brain {
    Claude(claude::ClaudeCode),
    #[cfg(feature = "direct")]
    Direct(Box<direct::Direct>),
    Other(chat::Chat),
    /// Nobody, because it could not be started. Everything that needs no thinking goes on, and whoever asks hears why.
    Nobody { why: String },
}

impl Brain {
    /// Claude is ready for the first question a second or two later, so start it ahead of time.
    pub fn start(thinker: &Thinker, instructions: &str) -> Self {
        Self::or_nobody(match thinker {
            Thinker::Claude { model, key, effort } => claude::ClaudeCode::start(model, key.as_ref(), *effort, instructions, &[]).map(Self::Claude),
            #[cfg(feature = "direct")]
            Thinker::Direct { model, key, place, effort, purse } => direct::Direct::new(*place, model, key, *effort, purse, instructions, None).map(|claude| Self::Direct(Box::new(claude))),
            Thinker::Other(endpoint) => chat::Chat::new(endpoint.clone(), instructions, None).map(Self::Other),
            #[cfg(feature = "direct")]
            Thinker::Metered(endpoint, purse, provider) => chat::Chat::new(endpoint.clone(), instructions, None).map(|chat| Self::Other(chat.out_of(purse, *provider))),
        })
    }

    /// A fresh talk for a search, without the agent's history.
    pub fn start_searcher(thinker: &Thinker, instructions: &str) -> Self {
        Self::or_nobody(match thinker {
            Thinker::Claude { model, key, effort } => claude::ClaudeCode::start_with("WebSearch", model, key.as_ref(), *effort, instructions, &[]).map(Self::Claude),
            #[cfg(feature = "direct")]
            Thinker::Direct { model, key, place, effort, purse } => direct::Direct::new(*place, model, key, *effort, purse, instructions, None).map(|claude| Self::Direct(Box::new(claude))),
            #[cfg(feature = "direct")]
            Thinker::Metered(..) => return Self::start(thinker, instructions),
            Thinker::Other(_) => Err(BrainError::Refused("no search for this provider on the Mac".into())),
        })
    }

    fn or_nobody(started: Result<Self, BrainError>) -> Self {
        started.unwrap_or_else(|error| {
            warn!(%error, "nobody can think");
            Self::Nobody { why: error.to_string() }
        })
    }

    /// Whether anybody is there to be asked.
    pub fn is_there(&mut self) -> bool {
        match self {
            Self::Claude(claude) => claude.is_running(),
            #[cfg(feature = "direct")]
            Self::Direct(_) => true,
            Self::Other(_) => true,
            Self::Nobody { .. } => false,
        }
    }

    /// Opens the line to this provider while nobody has a question yet, which costs nothing. A question within the next minute goes over it.
    #[cfg(feature = "direct")]
    pub async fn dial(provider: Provider) -> Result<(), BrainError> {
        match provider.base() {
            None => direct::dial().await,
            Some(base) => chat::dial(base).await,
        }
    }

    /// The Claudes that this key may use and whose price is known, for nothing.
    #[cfg(feature = "direct")]
    pub async fn claudes(place: Place, key: &Secret) -> Result<Vec<String>, BrainError> {
        direct::Direct::models(place, key).await
    }

    /// Whether Claude takes a key, for a few thousandths of a cent. Nothing but a question shows that it is paid for, too.
    pub async fn check_key(key: &Secret) -> Result<(), BrainError> {
        let mut claude = claude::ClaudeCode::start(CHEAPEST, Some(key), Some(Effort::Low), "Answer with ok.", &[])?;
        claude.ask("ok?", None).await?;
        claude.whole().await.map(drop)
    }

    /// Asks one question whose answer is a form: JSON as `schema` describes it.
    pub async fn fill_in(thinker: &Thinker, instructions: &str, schema: &str, message: &str) -> Result<String, BrainError> {
        match thinker {
            Thinker::Claude { model, key, effort } => {
                let mut brain = claude::ClaudeCode::start(model, key.as_ref(), *effort, instructions, &["--json-schema", schema])?;
                brain.ask(message, None).await?;
                brain.whole().await
            }
            #[cfg(feature = "direct")]
            Thinker::Direct { model, key, place, effort, purse } => {
                let mut claude = direct::Direct::new(*place, model, key, *effort, purse, instructions, Some(schema))?;
                claude.ask(message, None)?;
                claude.whole().await
            }
            Thinker::Other(endpoint) => {
                let mut chat = chat::Chat::new(endpoint.clone(), instructions, Some(schema))?;
                chat.ask(message, None);
                chat.whole().await
            }
            #[cfg(feature = "direct")]
            Thinker::Metered(endpoint, purse, provider) => {
                let mut chat = chat::Chat::new(endpoint.clone(), instructions, Some(schema))?.out_of(purse, *provider);
                chat.ask(message, None);
                chat.whole().await
            }
        }
    }

    /// A single answer about JPEGs in base64. This talk is dropped even if the answer never arrives.
    pub async fn inspect(mut self, message: &str, pictures: Vec<String>) -> Result<String, BrainError> {
        match &mut self {
            Self::Claude(claude) => {
                // what is no picture shows nothing
                let Ok(jpegs) = pictures.iter().map(|picture| BASE64.decode(picture)).collect::<Result<Vec<_>, _>>() else { return Ok(String::new()) };
                claude.ask_with_pictures(message, &jpegs.iter().map(Vec::as_slice).collect::<Vec<_>>()).await?;
            }
            #[cfg(feature = "direct")]
            Self::Direct(claude) => {
                let blocks = pictures.into_iter().map(direct::photo).collect();
                claude.ask_with(message, blocks)?;
            }
            Self::Other(chat) => chat.inspect(message, pictures)?,
            Self::Nobody { why } => return Err(BrainError::Start(std::io::Error::other(why.clone()))),
        }
        self.whole().await
    }

    /// Sends a message, with a JPEG if there is one. The answer comes line by line from `next_line`. What was still coming
    /// of the last answer is dropped.
    pub async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.ask_with_pictures(message, picture.as_slice()).await
    }

    /// The same with JPEGs in the order in which they are to be looked at.
    pub async fn ask_with_pictures(&mut self, message: &str, pictures: &[&[u8]]) -> Result<(), BrainError> {
        match self {
            Self::Claude(claude) => claude.ask_with_pictures(message, pictures).await,
            #[cfg(feature = "direct")]
            Self::Direct(claude) => claude.ask_with_pictures(message, pictures),
            Self::Other(chat) => {
                chat.ask_with_pictures(message, pictures);
                Ok(())
            }
            Self::Nobody { why } => Err(BrainError::Start(std::io::Error::other(why.clone()))),
        }
    }

    /// The next whole line of the answer, as soon as it is written. `None` when the answer is over.
    pub async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        match self {
            Self::Claude(claude) => claude.next_line().await,
            #[cfg(feature = "direct")]
            Self::Direct(claude) => claude.next_line().await,
            Self::Other(chat) => chat.next_line().await,
            Self::Nobody { why } => Err(BrainError::Start(std::io::Error::other(why.clone()))),
        }
    }

    /// What it has written of the lines nobody has taken yet, while it writes.
    pub fn written(&self) -> Option<watch::Receiver<String>> {
        match self {
            Self::Claude(claude) => Some(claude.written()),
            #[cfg(feature = "direct")]
            Self::Direct(claude) => Some(claude.written()),
            Self::Other(chat) => Some(chat.written()),
            Self::Nobody { .. } => None,
        }
    }

    /// A Claude Code that says what this script prints.
    #[cfg(test)]
    pub(crate) fn played(script: &str) -> Self {
        Self::Claude(claude::ClaudeCode::played(script))
    }

    /// What its tools bring, one after the other, before it says anything about it. Only Claude has some.
    pub async fn found(&mut self) -> Result<Option<String>, BrainError> {
        match self {
            Self::Claude(claude) => claude.found().await,
            #[cfg(feature = "direct")]
            Self::Direct(_) => Ok(None),
            Self::Other(_) => Ok(None),
            Self::Nobody { why } => Err(BrainError::Start(std::io::Error::other(why.clone()))),
        }
    }

    /// Whether they are to bring something more.
    pub fn is_searching(&self) -> bool {
        matches!(self, Self::Claude(claude) if claude.is_searching())
    }

    /// The whole answer, for whoever has no use for half of it.
    pub async fn whole(&mut self) -> Result<String, BrainError> {
        match self {
            Self::Claude(claude) => claude.whole().await,
            #[cfg(feature = "direct")]
            Self::Direct(claude) => claude.whole().await,
            Self::Other(chat) => chat.whole().await,
            Self::Nobody { why } => Err(BrainError::Start(std::io::Error::other(why.clone()))),
        }
    }

    /// A fresh one does not know how much of the plan is used until it has answered.
    pub fn keep_allowance(&mut self, allowance: Allowance) {
        if let Self::Claude(claude) = self {
            claude.allowance = allowance;
        }
    }

    /// How much of the owner's plan was used when it last answered.
    pub fn allowance(&self) -> Allowance {
        match self {
            Self::Claude(claude) => claude.allowance.clone(),
            #[cfg(feature = "direct")]
            Self::Direct(_) => Allowance::default(),
            Self::Other(_) | Self::Nobody { .. } => Allowance::default(),
        }
    }
}

/// The first whole line of what has come so far, which is taken out of it. Empty ones are left out.
fn take_line(pending: &mut String) -> Option<String> {
    while let Some((line, rest)) = pending.split_once('\n') {
        let line = line.trim().to_owned();
        *pending = rest.to_owned();
        if !line.is_empty() {
            return Some(line);
        }
    }
    None
}

/// What is left when nothing more comes.
fn take_rest(pending: &mut String) -> Option<String> {
    Some(std::mem::take(pending).trim().to_owned()).filter(|line| !line.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::provider::{Provider, SONNET};

    /// Every step would wait for whoever judges or listens beside it.
    #[test]
    fn only_whoever_does_the_request_thinks_as_much_as_he_has_chosen() {
        let chosen = |provider, model: &str, takes_effort, effort| Thinker::new(&Choice { provider, model: model.into(), takes_effort, effort }, None);
        for (provider, model) in [(Provider::ClaudePlan, "claude-opus-5-6"), (Provider::Ollama, "some")] {
            let [low, high] = [Effort::Low, Effort::High].map(|effort| chosen(provider, model, true, effort));
            assert_ne!(low, high);
            assert_eq!((high.quick(), high.with_claude(model)), (low.clone(), low));
        }
        // whoever thinks less than that is not told to think more, and one that cannot be told is not
        assert_eq!(chosen(Provider::Ollama, "some", true, Effort::None).quick(), chosen(Provider::Ollama, "some", true, Effort::None));
        let untold = chosen(Provider::ClaudePlan, "claude-haiku-4-5-20251001", false, Effort::High);
        assert_eq!((untold.quick(), untold.with_claude(SONNET)), (untold.clone(), Thinker::plan(SONNET)));
    }

    #[cfg(feature = "direct")]
    #[test]
    fn the_same_holds_for_the_phone_alone() {
        let purse = Purse::new(Limits { request: DOLLAR, day: DOLLAR }, 0);
        let claude = |model: &str, effort| Thinker::Direct { model: model.into(), key: Secret::new("invented"), place: Place::Here(9), effort, purse: purse.clone() };
        assert_eq!((claude("some", Effort::Max).quick(), claude("some", Effort::Max).with_claude(SONNET)), (claude("some", Effort::Low), claude(SONNET, Effort::Low)));
        let other = |effort| Thinker::Metered(Endpoint { base: "http://127.0.0.1:9/v1".into(), key: None, model: "some".into(), effort: Some(effort) }, purse.clone(), Provider::OpenAi);
        assert_eq!((other(Effort::High).quick(), other(Effort::High).with_claude(SONNET)), (other(Effort::Low), other(Effort::Low)));
    }
}
