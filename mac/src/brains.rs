//! The page "Beyin": whom the owner lets think, the keys he gave for that, and how well a model does before he trusts it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::{info, warn};

use crate::brain::{self, Brain, BrainError, Thinker};
use crate::core::prompt;
use crate::core::provider::{Choice, Provider, Secret, explain};
use crate::core::trial;
use crate::store::{self, StoreError, Thoughts};

/// What the owner does on the page.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Wish {
    /// Kept once its provider has accepted it.
    Key { provider: Provider, key: Secret },
    DropKey { provider: Provider },
    /// Which models there are.
    List { provider: Provider },
    /// Examines a model.
    Try { provider: Provider, model: String },
    /// Lets it think from now on. It has to have been examined.
    Use { provider: Provider, model: String },
}

/// How a model did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trial {
    pub choice: Choice,
    pub right: usize,
    pub of: usize,
    /// Until the first line of an answer, in the middle of all of them.
    pub ms: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Kept {
    pub used: Choice,
    /// The last examination with each provider.
    pub trials: Vec<Trial>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Page {
    used: Choice,
    providers: Vec<Row>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
struct Row {
    provider: Provider,
    has_key: bool,
    /// The last characters of the key.
    #[serde(skip_serializing_if = "String::is_empty")]
    key_end: String,
    models: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trial: Option<Trial>,
    /// It is being asked right now.
    is_busy: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    trouble: Option<String>,
}

/// What came back from a provider.
pub enum News {
    Models(Provider, Vec<String>),
    Accepted(Provider, Secret, Vec<String>),
    Tried(Trial),
    Failed(Provider, String),
}

pub struct Brains {
    kept: Thoughts,
    keys: BTreeMap<Provider, Secret>,
    models: BTreeMap<Provider, Vec<String>>,
    busy: BTreeSet<Provider>,
    troubles: BTreeMap<Provider, String>,
    news: (mpsc::UnboundedSender<News>, mpsc::UnboundedReceiver<News>),
    /// What he did on the page while the phone was busy.
    pub postponed: Vec<Wish>,
}

impl Brains {
    pub fn load() -> Result<Self, StoreError> {
        let keys = Provider::ALL.into_iter().filter(|provider| provider.needs_key()).filter_map(|provider| Some((provider, store::brain_key(provider)?))).collect();
        Ok(Self::with(Thoughts::load()?, keys))
    }

    pub(crate) fn with(kept: Thoughts, keys: BTreeMap<Provider, Secret>) -> Self {
        Self { kept, keys, models: BTreeMap::new(), busy: BTreeSet::new(), troubles: BTreeMap::new(), news: mpsc::unbounded_channel(), postponed: Vec::new() }
    }

    /// Who thinks now.
    pub fn thinker(&self) -> Thinker {
        let used = &self.kept.now().used;
        Thinker::new(used, self.keys.get(&used.provider).cloned())
    }

    pub fn provider(&self) -> Provider {
        self.kept.now().used.provider
    }

    pub fn page(&self) -> Page {
        let kept = self.kept.now();
        let row = |provider: Provider| {
            let key = self.keys.get(&provider);
            let known: Vec<String> = provider.models().iter().map(|model| (*model).to_owned()).collect();
            Row {
                provider,
                has_key: key.is_some(),
                key_end: key.map(|key| key.end()).unwrap_or_default(),
                models: self.models.get(&provider).cloned().unwrap_or(known),
                trial: kept.trials.iter().find(|trial| trial.choice.provider == provider).cloned(),
                is_busy: self.busy.contains(&provider),
                trouble: self.troubles.get(&provider).cloned(),
            }
        };
        Page { used: kept.used.clone(), providers: Provider::ALL.map(row).to_vec() }
    }

    /// Does what the owner wants on the page. Returns whether somebody else thinks from now on.
    pub fn obey(&mut self, wish: Wish) -> Result<bool, StoreError> {
        match wish {
            Wish::Key { provider, key } => self.ask(provider, async move {
                let Some(base) = provider.base() else {
                    Brain::check_key(&key).await?;
                    return Ok(News::Accepted(provider, key, provider.models().iter().map(|model| (*model).to_owned()).collect()));
                };
                let models = brain::models(base, Some(&key)).await?;
                Ok(News::Accepted(provider, key, models))
            }),
            Wish::DropKey { provider } => {
                store::drop_brain_key(provider)?;
                self.keys.remove(&provider);
                self.models.remove(&provider);
                self.troubles.remove(&provider);
                if self.provider() == provider {
                    let kept = self.kept.now().clone();
                    self.kept.change(Kept { used: Choice::default(), ..kept })?;
                    return Ok(true);
                }
            }
            Wish::List { provider } => {
                if let Some(base) = provider.base()
                    && !self.models.contains_key(&provider)
                {
                    let key = self.keys.get(&provider).cloned();
                    if key.is_some() || !provider.needs_key() {
                        self.ask(provider, async move { Ok(News::Models(provider, brain::models(base, key.as_ref()).await?)) });
                    }
                }
            }
            Wish::Try { provider, model } => {
                let key = self.keys.get(&provider).cloned();
                self.ask(provider, async move { Ok(News::Tried(examine(Choice { provider, model, takes_effort: true }, key).await?)) });
            }
            Wish::Use { provider, model } => {
                let kept = self.kept.now().clone();
                let tried = kept.trials.iter().find(|trial| trial.choice.provider == provider && trial.choice.model == model).map(|trial| trial.choice.clone());
                // the owner's plan with the Claude everything was tried with needs no examination
                let Some(used) = tried.or_else(|| Some(Choice::default()).filter(|usual| usual.provider == provider && usual.model == model)) else { return Ok(false) };
                if used != kept.used {
                    info!(provider = ?used.provider, model = used.model, "somebody else thinks from now on");
                    self.kept.change(Kept { used, ..kept })?;
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// What a provider has answered meanwhile.
    pub async fn news(&mut self) -> Option<News> {
        self.news.1.recv().await
    }

    pub fn take(&mut self, news: News) -> Result<(), StoreError> {
        match news {
            News::Models(provider, models) => {
                self.busy.remove(&provider);
                self.models.insert(provider, models);
            }
            News::Accepted(provider, key, models) => {
                self.busy.remove(&provider);
                store::keep_brain_key(provider, &key)?;
                self.keys.insert(provider, key);
                self.models.insert(provider, models);
            }
            News::Tried(trial) => {
                self.busy.remove(&trial.choice.provider);
                info!(provider = ?trial.choice.provider, model = trial.choice.model, right = trial.right, of = trial.of, ms = trial.ms, "a model was examined");
                let mut kept = self.kept.now().clone();
                kept.trials.retain(|old| old.choice.provider != trial.choice.provider);
                kept.trials.push(trial);
                self.kept.change(kept)?;
            }
            News::Failed(provider, why) => {
                self.busy.remove(&provider);
                self.troubles.insert(provider, why);
            }
        }
        Ok(())
    }

    fn ask(&mut self, provider: Provider, work: impl Future<Output = Result<News, BrainError>> + Send + 'static) {
        if !self.busy.insert(provider) {
            return;
        }
        self.troubles.remove(&provider);
        let tell = self.news.0.clone();
        tokio::spawn(async move {
            let news = work.await.unwrap_or_else(|error| {
                warn!(%error, ?provider, "a provider gave no answer");
                News::Failed(provider, explain(provider, error.trouble()))
            });
            let _ = tell.send(news);
        });
    }
}

/// Lets a model answer some requests on invented screens.
pub async fn examine(choice: Choice, key: Option<Secret>) -> Result<Trial, BrainError> {
    match answer_all(&Thinker::new(&choice, key.clone())).await {
        // a model that cannot think does not like to be told to think less
        Err(BrainError::Status { status: 400, body, .. }) if body.contains("reasoning") => {
            let choice = Choice { takes_effort: false, ..choice };
            let (right, ms) = answer_all(&Thinker::new(&choice, key)).await?;
            Ok(Trial { choice, right, of: trial::QUESTIONS.len(), ms })
        }
        result => {
            let (right, ms) = result?;
            Ok(Trial { choice, right, of: trial::QUESTIONS.len(), ms })
        }
    }
}

/// How many answers were right, and how long the first line took in the middle.
async fn answer_all(thinker: &Thinker) -> Result<(usize, u64), BrainError> {
    let mut brain = Brain::start(thinker, &prompt::SYSTEM);
    let (mut right, mut times) = (0, Vec::new());
    for question in &trial::QUESTIONS {
        let start = Instant::now();
        brain.ask(&question.message(), None).await?;
        let mut answer = Vec::new();
        while let Some(line) = brain.next_line().await? {
            if answer.is_empty() {
                times.push(start.elapsed().as_millis() as u64);
            }
            answer.push(line);
        }
        let is_right = question.is_right(&answer);
        // the screens are invented, so nothing of the owner's is in it
        if !is_right {
            info!(question = question.task, ?answer, "a wrong answer in an examination");
        }
        right += usize::from(is_right);
    }
    times.sort_unstable();
    Ok((right, times.get(times.len() / 2).copied().unwrap_or_default()))
}
