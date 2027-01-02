//! The page "Beyin": whom the owner lets think, the keys he gave for that, and how well a model does before he trusts it.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tracing::{info, warn};

use crate::brain::{self, Brain, BrainError, Thinker};
use crate::core::prompt;
use crate::core::provider::{self, Choice, Effort, Offered, Provider, Secret, explain};
use crate::core::trial;
use crate::store::{self, StoreError, Thoughts};

/// A service that was just started has enough to start besides.
const BEFORE_LOOKING: Duration = Duration::from_secs(30);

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
    /// Lets it think from now on. It has to stand in the list of its provider, or to have been examined.
    Use { provider: Provider, model: String },
    /// Lets whoever thinks now think so much about what he asks for.
    Effort { effort: Effort },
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
    /// How much each can be told to think. One that is not in here is not told.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    efforts: BTreeMap<String, Vec<Effort>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    trial: Option<Trial>,
    /// It is being asked right now.
    is_busy: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    trouble: Option<String>,
}

/// What came back from a provider. Where it has named no models, those that are known stay there.
pub enum News {
    Models(Provider, Vec<Offered>),
    Accepted(Provider, Secret, Vec<Offered>),
    Tried(Trial),
    Failed(Provider, String),
}

pub struct Brains {
    kept: Thoughts,
    keys: BTreeMap<Provider, Secret>,
    models: BTreeMap<Provider, Vec<Offered>>,
    /// From then on it is asked once which Claudes there are, whether he looks at the page or not.
    looks_from: Option<Instant>,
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
        Self { kept, keys, models: BTreeMap::new(), looks_from: Some(Instant::now() + BEFORE_LOOKING), busy: BTreeSet::new(), troubles: BTreeMap::new(), news: mpsc::unbounded_channel(), postponed: Vec::new() }
    }

    /// Who thinks now, and as much as he has chosen.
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
            let (key, offered) = (self.keys.get(&provider), self.offered(provider));
            let trial = kept.trials.iter().find(|trial| trial.choice.provider == provider);
            // one that did not want to hear it when it was examined would not hear it now either
            let is_told = |model: &Offered| !model.efforts.is_empty() && trial.is_none_or(|trial| trial.choice.takes_effort || trial.choice.model != model.id);
            Row {
                provider,
                has_key: key.is_some(),
                key_end: key.map(|key| key.end()).unwrap_or_default(),
                models: offered.iter().map(|model| model.id.clone()).collect(),
                efforts: offered.iter().filter(|model| is_told(model)).map(|model| (model.id.clone(), model.efforts.clone())).collect(),
                trial: trial.cloned(),
                is_busy: self.busy.contains(&provider),
                trouble: self.troubles.get(&provider).cloned(),
            }
        };
        Page { used: kept.used.clone(), providers: Provider::ALL.map(row).to_vec() }
    }

    /// What he can choose from: the models that a provider has named, and until then those that are known anyway.
    fn offered(&self, provider: Provider) -> Vec<Offered> {
        self.models.get(&provider).cloned().unwrap_or_else(|| described(provider, provider.models().iter().map(|model| (*model).to_owned())))
    }

    /// How much this model can be told to think. Of one that stands in no list, perhaps because nobody has asked for one yet, it is what is known of models like it.
    fn efforts(&self, provider: Provider, model: &str) -> Vec<Effort> {
        self.offered(provider).into_iter().find(|offered| offered.id == model).map_or_else(|| provider::efforts(provider, model), |offered| offered.efforts)
    }

    /// Does what the owner wants on the page. Returns whether somebody else thinks from now on, or the same one otherwise.
    pub fn obey(&mut self, wish: Wish) -> Result<bool, StoreError> {
        match wish {
            Wish::Key { provider, key } => self.ask(provider, async move {
                if provider.base().is_none() {
                    Brain::check_key(&key).await?;
                }
                let models = listed(provider, Some(&key)).await?;
                Ok(News::Accepted(provider, key, models))
            }),
            Wish::DropKey { provider } => {
                store::drop_brain_key(provider)?;
                self.keys.remove(&provider);
                self.models.remove(&provider);
                self.troubles.remove(&provider);
                if self.provider() == provider {
                    return self.let_think(Choice::default());
                }
            }
            Wish::List { provider } => if !self.models.contains_key(&provider) { self.ask_for_models(provider) },
            Wish::Try { provider, model } => {
                let (key, takes_effort) = (self.keys.get(&provider).cloned(), !self.efforts(provider, &model).is_empty());
                self.ask(provider, async move { Ok(News::Tried(examine(Choice { provider, model, takes_effort, effort: Effort::Low }, key).await?)) });
            }
            Wish::Use { provider, model } => {
                let tried = self.kept.now().trials.iter().find(|trial| trial.choice.provider == provider && trial.choice.model == model).map(|trial| trial.choice.takes_effort);
                let is_known = tried.is_some() || self.offered(provider).iter().any(|offered| offered.id == model);
                // without his key the same Claude would think on his plan
                if !is_known || (provider.needs_key() && !self.keys.contains_key(&provider)) {
                    warn!(?provider, model, is_known, "this one cannot be chosen");
                    return Ok(false);
                }
                let takes_effort = tried.unwrap_or_else(|| !self.efforts(provider, &model).is_empty());
                return self.let_think(Choice { provider, model, takes_effort, effort: Effort::Low });
            }
            Wish::Effort { effort } => {
                let used = self.kept.now().used.clone();
                if !used.takes_effort || !self.efforts(used.provider, &used.model).contains(&effort) {
                    warn!(provider = ?used.provider, model = used.model, effort = effort.name(), "whoever thinks cannot be told to think so much");
                    return Ok(false);
                }
                return self.keep(Choice { effort, ..used });
            }
        }
        Ok(false)
    }

    /// Somebody else thinks, and as much as the one before if he can be told so. Otherwise it is a little.
    fn let_think(&mut self, choice: Choice) -> Result<bool, StoreError> {
        let before = self.kept.now().used.effort;
        let takes_it = choice.takes_effort && self.efforts(choice.provider, &choice.model).contains(&before);
        self.keep(Choice { effort: if takes_it { before } else { Effort::Low }, ..choice })
    }

    /// Returns whether that changes anything.
    fn keep(&mut self, used: Choice) -> Result<bool, StoreError> {
        let kept = self.kept.now().clone();
        if used == kept.used {
            return Ok(false);
        }
        info!(provider = ?used.provider, model = used.model, effort = used.effort.name(), "who thinks from now on");
        self.kept.change(Kept { used, ..kept })?;
        Ok(true)
    }

    fn ask_for_models(&mut self, provider: Provider) {
        let key = self.keys.get(&provider).cloned();
        if key.is_some() || !provider.needs_key() {
            self.ask(provider, async move { Ok(News::Models(provider, listed(provider, key.as_ref()).await?)) });
        }
    }

    /// Call now and then while nobody wants anything. Asks once which Claudes there are, so that they stand there when he looks for them.
    pub fn look_around(&mut self) {
        if self.is_time_to_look() {
            self.ask_for_models(Provider::ClaudePlan);
            self.ask_for_models(Provider::ClaudeKey);
        }
    }

    /// While somebody is asked already, as in an examination, it waits for the next time.
    fn is_time_to_look(&mut self) -> bool {
        self.busy.is_empty() && self.looks_from.take_if(|from| *from <= Instant::now()).is_some()
    }

    /// The Mac is signed in with another account, which may have other Claudes.
    pub fn meets_another_account(&mut self) {
        self.looks_from = Some(Instant::now());
    }

    /// What a provider has answered meanwhile.
    pub async fn news(&mut self) -> Option<News> {
        self.news.1.recv().await
    }

    pub fn take(&mut self, news: News) -> Result<(), StoreError> {
        match news {
            News::Models(provider, models) => {
                self.busy.remove(&provider);
                self.offers(provider, models);
            }
            News::Accepted(provider, key, models) => {
                self.busy.remove(&provider);
                store::keep_brain_key(provider, &key)?;
                self.keys.insert(provider, key);
                self.offers(provider, models);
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

    /// What was named before, by another account or with another key, holds no longer.
    fn offers(&mut self, provider: Provider, models: Vec<Offered>) {
        self.models.remove(&provider);
        if !models.is_empty() {
            self.models.insert(provider, models);
        }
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

/// Names alone say nothing of how much a model can be told to think.
fn described(provider: Provider, names: impl IntoIterator<Item = String>) -> Vec<Offered> {
    names.into_iter().map(|id| Offered { efforts: provider::efforts(provider, &id), id }).collect()
}

/// The models of a provider. Claude Code says by itself which Claudes there are. If it does not, or in another form than today, nobody has to hear of that.
async fn listed(provider: Provider, key: Option<&Secret>) -> Result<Vec<Offered>, BrainError> {
    if let Some(base) = provider.base() {
        return Ok(described(provider, brain::models(base, key).await?));
    }
    let start = Instant::now();
    let models = brain::claudes(key).await.inspect_err(|error| warn!(?provider, why = error.trouble().kind(), "nobody says which Claudes there are")).unwrap_or_default();
    info!(?provider, models = models.len(), ms = start.elapsed().as_millis(), "looked which Claudes there are");
    Ok(models)
}

/// Lets a model answer some requests on invented screens.
pub async fn examine(choice: Choice, key: Option<Secret>) -> Result<Trial, BrainError> {
    let thinker = Thinker::new(&choice, key);
    let (right, ms) = answer_all(&thinker).await?;
    // one that does not like to be told how much to think has said so by now
    let takes_effort = if let Thinker::Other(endpoint) = &thinker { endpoint.told().is_some() } else { choice.takes_effort };
    Ok(Trial { choice: Choice { takes_effort, ..choice }, right, of: trial::QUESTIONS.len(), ms })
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

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::{Value, json};

    use super::*;
    use crate::core::provider::SONNET;

    /// What he has chosen so far, in a folder that goes with it.
    struct Stage {
        brains: Brains,
        folder: PathBuf,
    }

    impl Stage {
        /// `kept`: the file as it stands there, if there is one.
        fn new(kept: Option<&str>) -> Self {
            let folder = std::env::temp_dir().join(format!("freefall-test-{:016x}", rand::random::<u64>()));
            std::fs::create_dir_all(&folder).expect("a folder");
            if let Some(kept) = kept {
                std::fs::write(folder.join("brain.json"), kept).expect("written");
            }
            Self { brains: Brains::with(Thoughts::load_from(&folder).expect("it is read"), BTreeMap::new()), folder }
        }

        fn wants(&mut self, wish: Value) -> bool {
            self.brains.obey(serde_json::from_value(wish).expect("a wish of the app")).expect("kept")
        }

        fn page(&self) -> Value {
            serde_json::to_value(self.brains.page()).expect("a page")
        }

        /// As Claude Code tells it.
        fn hears_of(&mut self, provider: Provider, models: &[(&str, &[Effort])]) {
            let models = models.iter().map(|(id, efforts)| Offered { id: (*id).into(), efforts: efforts.to_vec() }).collect();
            self.brains.take(News::Models(provider, models)).expect("taken");
        }

        fn tries(&mut self, choice: Choice) {
            self.brains.take(News::Tried(Trial { choice, right: 7, of: 7, ms: 900 })).expect("kept");
        }
    }

    impl Drop for Stage {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.folder).expect("clean up");
        }
    }

    const ALL: &[Effort] = &[Effort::Low, Effort::Medium, Effort::High, Effort::Xhigh, Effort::Max];
    const HAIKU: &str = "claude-haiku-4-5-20251001";

    fn of_claude(model: &str, takes_effort: bool, effort: Effort) -> Thinker {
        Thinker::new(&Choice { provider: Provider::ClaudePlan, model: model.into(), takes_effort, effort }, None)
    }

    /// He chose one in the app, and nothing came of it (2027-01-02).
    #[test]
    fn whoever_stands_in_the_list_thinks_without_an_examination_and_nobody_else_does() {
        let mut stage = Stage::new(None);
        let uses = |provider: &str, model: &str| json!({ "do": "use", "provider": provider, "model": model });
        // as long as no list came, the three that are known stand there
        assert!(stage.wants(uses("claude_plan", "claude-opus-5-6")) && !stage.wants(uses("claude_plan", "claude-opus-4-8")));
        stage.hears_of(Provider::ClaudePlan, &[("claude-opus-4-8", ALL), (HAIKU, &[])]);
        assert!(stage.wants(uses("claude_plan", "claude-opus-4-8")));
        assert_eq!(stage.brains.thinker(), of_claude("claude-opus-4-8", true, Effort::Low));
        assert!(!stage.wants(uses("claude_plan", "claude-opus-4-8")), "he thinks already");
        for (provider, model) in [("claude_plan", "claude-opus-9"), ("ollama", "claude-opus-4-8"), ("openai", "gpt-7"), ("claude_key", SONNET)] {
            assert!(!stage.wants(uses(provider, model)), "{model} of {provider}");
            assert_eq!(stage.brains.thinker(), of_claude("claude-opus-4-8", true, Effort::Low));
        }
        // one that was examined may stand in no list, as after the service was started anew
        stage.tries(Choice { provider: Provider::Ollama, model: "small".into(), takes_effort: false, effort: Effort::Low });
        assert!(stage.wants(uses("ollama", "small")));
        assert!(matches!(stage.brains.thinker(), Thinker::Other(endpoint) if endpoint.model == "small" && endpoint.effort.is_none()));
    }

    #[test]
    fn he_chooses_how_much_it_thinks_and_another_one_keeps_that_if_it_can() {
        let mut stage = Stage::new(None);
        stage.hears_of(Provider::ClaudePlan, &[("claude-opus-5-6", ALL), ("claude-opus-4-6", &[Effort::Low, Effort::Medium, Effort::High, Effort::Max]), (HAIKU, &[])]);
        let thinks = |stage: &mut Stage, effort: &str| stage.wants(json!({ "do": "effort", "effort": effort }));
        let uses = |stage: &mut Stage, model: &str| stage.wants(json!({ "do": "use", "provider": "claude_plan", "model": model }));
        // also of whoever thinks by himself, who does not stand in this list
        assert!(thinks(&mut stage, "medium") && !thinks(&mut stage, "medium"));
        assert_eq!(stage.brains.thinker(), of_claude(SONNET, true, Effort::Medium));
        assert!(uses(&mut stage, "claude-opus-5-6") && thinks(&mut stage, "high") && uses(&mut stage, "claude-opus-4-6"));
        assert_eq!(stage.brains.thinker(), of_claude("claude-opus-4-6", true, Effort::High));
        assert!(!thinks(&mut stage, "xhigh"), "there is no such level");
        assert_eq!(stage.page()["used"]["effort"], "high");
        // he cannot be told, and the next one begins with a little
        assert!(uses(&mut stage, HAIKU) && !thinks(&mut stage, "high"));
        assert_eq!(stage.brains.thinker(), of_claude(HAIKU, false, Effort::Low));
        assert!(uses(&mut stage, "claude-opus-5-6"));
        assert_eq!(Brains::with(Thoughts::load_from(&stage.folder).expect("it is read"), BTreeMap::new()).thinker(), of_claude("claude-opus-5-6", true, Effort::Low));
    }

    #[test]
    fn a_file_from_before_is_read_and_a_service_from_before_reads_the_new_one() {
        const BEFORE: &str = r#"{ "used": { "provider": "ollama", "model": "small", "takes_effort": true },
            "trials": [{ "choice": { "provider": "ollama", "model": "small", "takes_effort": true }, "right": 7, "of": 7, "ms": 900 }] }"#;
        let mut stage = Stage::new(Some(BEFORE));
        assert!(matches!(stage.brains.thinker(), Thinker::Other(endpoint) if endpoint.model == "small" && endpoint.effort == Some(Effort::Low)));
        assert!(stage.wants(json!({ "do": "effort", "effort": "high" })));
        // all that it needs
        #[derive(Deserialize)]
        #[allow(dead_code)]
        struct Choice { provider: Provider, model: String, takes_effort: bool }
        #[derive(Deserialize)]
        #[allow(dead_code)]
        struct Trial { choice: Choice, right: usize, of: usize, ms: u64 }
        #[derive(Deserialize)]
        struct Kept { used: Choice, trials: Vec<Trial> }
        let kept: Kept = serde_json::from_slice(&std::fs::read(stage.folder.join("brain.json")).expect("a file")).expect("it is understood");
        assert_eq!((kept.used.model.as_str(), kept.used.takes_effort, kept.trials.len()), ("small", true, 1));
    }

    #[test]
    fn the_page_says_how_much_each_can_be_told_to_think() {
        let mut stage = Stage::new(None);
        let row = |stage: &Stage, provider: &str| stage.page()["providers"].as_array().expect("rows").iter().find(|row| row["provider"] == provider).expect("a row").clone();
        let all = json!(["low", "medium", "high", "xhigh", "max"]);
        let three = json!({ "provider": "claude_plan", "has_key": false, "models": [SONNET, "claude-haiku-5-5", "claude-opus-5-6"], "efforts": { SONNET: all, "claude-haiku-5-5": all, "claude-opus-5-6": all }, "is_busy": false });
        assert_eq!(row(&stage, "claude_plan"), three);
        assert_eq!(stage.page()["used"], json!({ "provider": "claude_plan", "model": SONNET, "takes_effort": true, "effort": "low" }));
        stage.hears_of(Provider::ClaudePlan, &[("claude-opus-5-6", ALL), (HAIKU, &[]), ("claude-opus-4-6", &[Effort::Low, Effort::Max])]);
        let told = row(&stage, "claude_plan");
        assert_eq!((&told["models"], &told["efforts"]), (&json!(["claude-opus-5-6", HAIKU, "claude-opus-4-6"]), &json!({ "claude-opus-5-6": all, "claude-opus-4-6": ["low", "max"] })));
        assert_eq!(row(&stage, "claude_key")["models"], three["models"], "his key may have others than his plan");
        // and if none comes the next time, as with another account, those that are known stand there again
        stage.hears_of(Provider::ClaudePlan, &[]);
        assert_eq!(row(&stage, "claude_plan"), three);
        // of the others nobody says it, and one that was examined and did not like to hear it is not told
        assert!(row(&stage, "ollama").get("efforts").is_none());
        stage.brains.take(News::Models(Provider::Ollama, described(Provider::Ollama, ["small", "large"].map(str::to_owned)))).expect("taken");
        stage.tries(Choice { provider: Provider::Ollama, model: "small".into(), takes_effort: false, effort: Effort::Low });
        assert_eq!(row(&stage, "ollama")["efforts"], json!({ "large": ["low", "medium", "high"] }));
    }

    #[test]
    fn nobody_asks_twice_which_claudes_there_are_unless_the_account_is_another_one() {
        let mut stage = Stage::new(None);
        assert!(!stage.brains.is_time_to_look(), "the service has just started");
        stage.brains.looks_from = Some(Instant::now());
        stage.brains.busy.insert(Provider::ClaudePlan);
        assert!(!stage.brains.is_time_to_look(), "one is examined just now");
        stage.brains.busy.clear();
        assert!(stage.brains.is_time_to_look() && !stage.brains.is_time_to_look());
        stage.brains.meets_another_account();
        assert!(stage.brains.is_time_to_look());
    }
}
