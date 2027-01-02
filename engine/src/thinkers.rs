//! Whoever thinks for the agent inside the app, whoever judges his steps and whoever looks things up, made from the provider, the model and the key of the owner.
//! What they cost comes out of one purse for the request and one till for the day, which lasts on the disk (`freefall::store::Spent`).

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use freefall::brain::{self, Brain, BrainError, DOLLAR, Endpoint, Limits, Place, Purse, Thinker, Till};
use freefall::consent::{self, Judge};
use freefall::core::prompt;
use freefall::core::provider::{self, Effort, Offered, Provider, Secret, Trouble, explain_on_the_phone};
use freefall::handover;
use freefall::language::Language;
use freefall::ports::Mind;
use freefall::say;
use freefall::seal::Seal;
use freefall::store::Spent;
use freefall::web::{Failure, Question, Searcher, Web};
use tokio::runtime::Runtime;
use tokio::sync::mpsc;
use tracing::{info, warn};

/// Stands in every key of a test.
const INVENTED: &str = "invented";
const CENT: u64 = DOLLAR / 100;

/// Everything that is asked goes on in this one, also after the request is over: a line to a server belongs to the runtime in which it was opened, and the clients keep
/// their lines for the next request.
pub fn runtime() -> Option<&'static Runtime> {
    static RUNTIME: OnceLock<Option<Runtime>> = OnceLock::new();
    RUNTIME.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(1).thread_name("thinkers").enable_all().build().ok()).as_ref()
}

/// Whom the owner chose, as the app tells it with each request. The key is not in it.
#[derive(Clone, PartialEq, serde::Deserialize)]
pub struct Choice {
    provider: Provider,
    model: String,
    /// How much it is to think. `None`: a little.
    effort: Option<Effort>,
    request_cents: u32,
    day_cents: u32,
    /// Where a made-up server of a test listens on this very device, in place of the provider. Only an invented key is ever sent there.
    rehearsed_port: Option<u16>,
}

/// The key, and whose it is: nobody else is ever sent it.
static KEY: Mutex<Option<(Provider, Secret)>> = Mutex::new(None);

/// What was spent today, and in which folder that is kept.
static TILL: Mutex<Option<(PathBuf, Till)>> = Mutex::new(None);

fn locked<T>(what: &'static Mutex<T>) -> MutexGuard<'static, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether models of this provider can be asked from the phone. The plan is asked through a program on the Mac, and Ollama runs there.
fn is_on_the_phone(provider: Provider) -> bool {
    !matches!(provider, Provider::ClaudePlan | Provider::Ollama)
}

fn named(provider: &str) -> Option<Provider> {
    serde_json::from_value::<Provider>(provider.into()).ok().filter(|provider| is_on_the_phone(*provider))
}

/// `None` if it cannot be sent, so it is no key.
fn typed(key: &str) -> Option<Secret> {
    let key = Secret::new(key);
    let can_be_sent = !key.reveal().is_empty() && key.reveal().chars().all(|letter| letter.is_ascii_graphic());
    can_be_sent.then_some(key)
}

/// Keeps the key in place of the one before. `None` as the name or the key if they make no sense; then there is none any more.
pub fn keep_key(provider: Option<&str>, key: Option<&str>) -> bool {
    let kept = provider.and_then(named).zip(key.and_then(typed));
    let is_kept = kept.is_some();
    // whatever was wrong with the one before is over, but one that is only taken back for a while keeps it
    locked(&LAST).take_if(|(whose, _)| kept.as_ref().is_some_and(|kept| kept != whose));
    *locked(&KEY) = kept;
    if locked(&TALK).as_ref().is_some_and(|talk| locked(&KEY).as_ref() != Some(&talk.thinkers.whose)) {
        forget_talk();
    }
    is_kept
}

/// Finds out what was spent today, from the folder of the book. If nobody can read that, nothing more is spent.
pub fn open_till(folder: &Path, seal: &Seal) {
    let mut till = locked(&TILL);
    match Spent::load_from(folder, seal) {
        // the one that is open knows of answers whose cost is not told yet
        Ok(_) if till.as_ref().is_some_and(|(place, till)| place == folder && !till.is_shut()) => {}
        Ok(spent) => *till = Some((folder.to_owned(), spent.till())),
        Err(error) => {
            warn!(%error, "what was spent cannot be read");
            *till = None;
        }
    }
}

/// Whole cents of today, rounded up, with the most that an open answer can cost. `None` if nobody can read what was spent.
pub fn spent_cents() -> Option<u64> {
    let till = locked(&TILL);
    till.as_ref().filter(|(_, till)| !till.is_shut()).map(|(_, till)| till.used().div_ceil(CENT))
}

/// What the page hears about a key that was typed.
#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Checked {
    Models {
        models: Vec<String>,
        /// How much each can be told to think. One that is not in here is not told.
        #[serde(skip_serializing_if = "BTreeMap::is_empty")]
        efforts: BTreeMap<String, Vec<Effort>>,
    },
    Refused { kind: &'static str, status: Option<u16>, text: String },
}

/// Asks the provider for its models with a key that nobody keeps, and tells the one line about it, whatever comes. `false` if there is no such provider here:
/// then nothing is told.
pub fn check_key(provider: &str, key: Option<&str>, port: Option<u16>, language: Language, tell: impl FnOnce(&str) + Send + 'static) -> bool {
    let Some(provider) = named(provider) else { return false };
    let key = key.and_then(typed);
    let check = move || {
        let ask = async move {
            let key = key.ok_or(Trouble::Status(401))?;
            let models = match (provider, provider.base()) {
                (Provider::ClaudeKey, _) => Brain::claudes(port.map_or(Place::Anthropic, Place::Here), &key).await.map(|names| names.into_iter().map(|id| Offered { efforts: provider::efforts(provider, &id), id }).collect()),
                (_, base) => brain::offered(provider, &port.map_or_else(|| base.unwrap_or_default().to_owned(), |port| format!("http://127.0.0.1:{port}/v1")), &key).await,
            };
            models.map_err(|error| error.trouble())
        };
        let checked = catch_unwind(AssertUnwindSafe(|| runtime().map_or(Err(Trouble::Unreachable), |runtime| runtime.block_on(ask)))).unwrap_or(Err(Trouble::Unreachable));
        let line = match checked {
            Ok(offered) => Checked::Models {
                models: offered.iter().map(|model| model.id.clone()).collect(),
                efforts: offered.into_iter().filter(|model| !model.efforts.is_empty()).map(|model| (model.id, model.efforts)).collect(),
            },
            Err(trouble) => Checked::Refused { kind: trouble.kind(), status: if let Trouble::Status(status) = trouble { Some(status) } else { None }, text: explain_on_the_phone(provider, trouble) },
        };
        tell(&serde_json::to_string(&line).unwrap_or_else(|_| r#"{"type":"refused","kind":"unreachable","status":null,"text":""}"#.into()));
    };
    std::thread::Builder::new().name("key".into()).spawn(move || language.within(check)).is_ok()
}

/// Opens the line to the provider of the kept key, so that the first question does not wait for that. `false` if nobody would be asked: there is no key, or nobody can
/// write down what is spent.
pub fn dial() -> bool {
    let provider = locked(&KEY).as_ref().map(|(provider, _)| *provider).filter(|_| spent_cents().is_some());
    let Some((provider, runtime)) = provider.zip(runtime()) else { return false };
    runtime.spawn(async move {
        let start = Instant::now();
        match Brain::dial(provider).await {
            Ok(()) => info!(ms = start.elapsed().as_millis(), "the line to whoever thinks is open"),
            // the question opens one itself then
            Err(error) => warn!(%error, "the line to whoever thinks did not open"),
        }
    });
    true
}

/// A key and whose it is.
type Whose = (Provider, Secret);

/// Why a provider did not answer, in one word and without any of its own.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
struct Why {
    /// `Trouble::kind`
    kind: &'static str,
    /// Tells a key that was refused (401) from a server that is busy (529). Only with the kind "status".
    status: Option<u16>,
}

/// How it went with the provider the last time, if it went wrong, and with which key.
static LAST: Mutex<Option<(Whose, Why)>> = Mutex::new(None);

/// What an error says about the provider: `Some(None)` that it works, and `None` nothing, because it was ours.
fn told(error: &BrainError) -> Option<Option<Why>> {
    let trouble = match error {
        BrainError::Status { trouble, .. } => trouble.clone(),
        BrainError::Stopped(_) | BrainError::Silent => Trouble::Unreachable,
        BrainError::CutOff => return Some(None),
        _ => return None,
    };
    let status = if let Trouble::Status(status) = trouble { Some(status) } else { None };
    // whoever says what he will not answer was reached, took the key and is paid for it
    Some((trouble != Trouble::Declined).then(|| Why { kind: trouble.kind(), status }))
}

/// Remembers it unless another key was kept since: an old request may still be at it with the one before. A key that is only taken back for a while comes again.
fn remember(whose: &Whose, why: Option<Why>) {
    if locked(&KEY).as_ref().is_some_and(|kept| kept != whose) {
        return;
    }
    let mut last = locked(&LAST);
    if last.as_ref().is_none_or(|(of, _)| of == whose) {
        *last = why.map(|why| (whose.clone(), why));
    }
}

/// One line about the last trouble with the provider of the kept key. `None` if there is no key, or it answered since.
pub fn trouble() -> Option<String> {
    let key = locked(&KEY).clone()?;
    locked(&LAST).as_ref().filter(|(whose, _)| *whose == key).and_then(|(_, why)| serde_json::to_string(why).ok())
}

/// Somebody who thinks, and how that goes is remembered if it is done with a key of the owner's.
pub struct Watched {
    brain: Brain,
    whose: Option<Whose>,
}

impl Watched {
    pub fn without_key(brain: Brain) -> Self {
        Self { brain, whose: None }
    }

    pub async fn inspect(self, question: &str, pictures: Vec<String>) -> Result<String, BrainError> {
        let answer = self.brain.inspect(question, pictures).await;
        if let Some(whose) = self.whose {
            match &answer {
                Ok(_) => remember(&whose, None),
                Err(error) => if let Some(why) = told(error) { remember(&whose, why) },
            }
        }
        answer
    }

    fn note(&self, went: Option<Option<Why>>) {
        if let Some((whose, why)) = self.whose.as_ref().zip(went) {
            remember(whose, why);
        }
    }
}

impl Mind for Watched {
    async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        // that it was sent off says nothing yet
        let asked = self.brain.ask(message, picture).await;
        self.note(asked.as_ref().err().and_then(told));
        asked
    }

    async fn ask_with_pictures(&mut self, message: &str, pictures: &[&[u8]]) -> Result<(), BrainError> {
        let asked = self.brain.ask_with_pictures(message, pictures).await;
        self.note(asked.as_ref().err().and_then(told));
        asked
    }

    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        let line = self.brain.next_line().await;
        self.note(match &line {
            Ok(Some(_)) => Some(None),
            // also after a failure nothing more comes
            Ok(None) => None,
            Err(error) => told(error),
        });
        line
    }
}

/// So long whoever thought about the last request goes on with the next one, with all the pages he has read. Later the provider has forgotten them, too
/// (five minutes, platform.claude.com/docs/en/build-with-claude/prompt-caching), and what was said goes along in `Request::before` alone.
const MEMORY: Duration = Duration::from_secs(300);

struct Talk {
    chat: Option<String>,
    mind: Watched,
    thinkers: Thinkers,
    at: Duration,
}

/// Whoever thought about the request that ended last, with everything he has seen for it. He waits for the next words in that chat alone. Whoever needs `KEY` as well takes that after this one.
static TALK: Mutex<Option<Talk>> = Mutex::new(None);

/// How often everything that was talked about was to be forgotten. It changes only while `TALK` is held.
static FORGOTTEN: AtomicU64 = AtomicU64::new(0);

/// Nobody is to know any more what was talked about, also none of those who still think about a request.
pub fn forget_talk() {
    let talk = {
        let mut talk = locked(&TALK);
        FORGOTTEN.fetch_add(1, Ordering::SeqCst);
        talk.take()
    };
    // the line to the provider wants to be closed where it was opened
    let _runtime = runtime().map(tokio::runtime::Runtime::enter);
    drop(talk);
}

/// Everybody who thinks about one request.
pub struct Thinkers {
    choice: Choice,
    purse: Purse,
    thinker: Thinker,
    whose: Whose,
    /// Something that he had added was in this talk, so no way is learned from it.
    pub has_attachment: bool,
    /// What `FORGOTTEN` said when he began with this request.
    forgotten: u64,
}

impl Thinkers {
    /// `None` without a key of this provider, or if it cannot be asked from here. Every model is told to think only a little until it says that it does not take that.
    pub fn new(choice: &Choice) -> Option<Self> {
        let key = locked(&KEY).as_ref().filter(|(provider, _)| *provider == choice.provider).map(|(_, key)| key.clone())?;
        if choice.rehearsed_port.is_some() && !key.reveal().contains(INVENTED) {
            return None;
        }
        let limits = Limits { request: u64::from(choice.request_cents) * CENT, day: u64::from(choice.day_cents) * CENT };
        let purse = Purse::of(limits, &locked(&TILL).as_ref().map_or_else(Till::shut, |(_, till)| till.clone()));
        let (model, whose) = (choice.model.clone(), (choice.provider, key.clone()));
        let thinker = match choice.provider {
            Provider::ClaudeKey => Thinker::Direct { model, key, place: choice.rehearsed_port.map_or(Place::Anthropic, Place::Here), effort: choice.effort.unwrap_or(Effort::Low), purse: purse.clone() },
            provider => {
                let base = choice.rehearsed_port.map_or_else(|| provider.base().map(str::to_owned), |port| Some(format!("http://127.0.0.1:{port}/v1")))?;
                Thinker::Metered(Endpoint { base, key: Some(key), model, effort: Some(choice.effort.unwrap_or(Effort::Low)) }, purse.clone(), provider)
            }
        };
        Some(Self { choice: choice.clone(), purse, thinker, whose, has_attachment: false, forgotten: FORGOTTEN.load(Ordering::SeqCst) })
    }

    /// Whoever thought about the last request in this chat, if it was just now and the owner has chosen nobody else since. He has the whole limit of a request again. One who waits in another chat
    /// goes on waiting there.
    pub fn who_heard(choice: &Choice, chat: Option<&str>, now: Duration) -> Option<(Watched, Self)> {
        // the line to the provider wants to be closed where it was opened
        let _runtime = runtime().map(tokio::runtime::Runtime::enter);
        let is_late = |talk: &Talk| now.saturating_sub(talk.at) >= MEMORY;
        let talk = locked(&TALK).take_if(|talk| talk.chat.as_deref() == chat || is_late(talk))?;
        let is_his = locked(&KEY).as_ref() == Some(&talk.thinkers.whose);
        if talk.chat.as_deref() != chat || talk.thinkers.choice != *choice || !is_his || is_late(&talk) {
            return None;
        }
        talk.thinkers.purse.renew();
        Some((talk.mind, talk.thinkers))
    }

    /// He may go on about what was just done. Nobody is kept who knows something that was to be forgotten meanwhile.
    pub fn listen_on(self, mind: Watched, chat: Option<String>, now: Duration) {
        // as above, for this one or for the one whose place he takes
        let _runtime = runtime().map(tokio::runtime::Runtime::enter);
        let talk = Talk { chat, mind, thinkers: self, at: now };
        let over = {
            let mut kept = locked(&TALK);
            if talk.thinkers.forgotten == FORGOTTEN.load(Ordering::SeqCst) { kept.replace(talk) } else { Some(talk) }
        };
        drop(over);
    }

    /// Looks at the pictures that he has added, once.
    pub fn reader(&self) -> Watched {
        self.watched(Brain::start(&self.thinker, prompt::INSPECT))
    }

    /// A talk of its own each time, out of the same purse.
    pub fn mind(&self) -> Watched {
        self.watched(Brain::start(&self.thinker, prompt::system()))
    }

    /// Names the moments of a request that is over (`freefall::recount`), with instructions of its own.
    pub fn recounter(&self, instructions: &str) -> Watched {
        self.watched(Brain::start(&self.thinker.quick(), instructions))
    }

    /// The same thinker and purse, for what the request leaves to teach.
    pub fn thinker(&self) -> Thinker {
        self.thinker.clone()
    }

    fn watched(&self, brain: Brain) -> Watched {
        Watched { brain, whose: Some(self.whose.clone()) }
    }

    /// Only Claude has shown that he can judge. Without a judge the owner is asked.
    pub fn judge(&self) -> Option<Judge<Watched>> {
        self.thinker.is_claude().then(|| Judge::giving_way_to_the_owner(self.watched(Brain::start(&self.thinker.with_claude(consent::JUDGE_MODEL), consent::JUDGE))))
    }

    /// Tells what he means by what he says while a job waits for him.
    pub fn listener(&self) -> Watched {
        self.watched(Brain::start(&self.thinker.quick(), &prompt::told(handover::LISTENER)))
    }

    /// Searches only through the provider of the same key.
    pub fn web(&self) -> Option<Web> {
        let mut searcher = Searcher::new(&self.thinker)?;
        let whose = self.whose.clone();
        let (web, mut questions) = mpsc::unbounded_channel::<Question>();
        let language = Language::now();
        tokio::spawn(language.during(async move {
            while let Some(Question { purpose, text, opening, writing, mut reply }) = questions.recv().await {
                if reply.is_closed() { continue }
                let (answer, whose) = (searcher.answer(purpose, text, opening, writing), whose.clone());
                tokio::spawn(language.during(async move {
                    let found = tokio::select! {
                        biased;
                        // what is told so late would be taken for news of a later question
                        () = reply.closed() => return,
                        found = answer => found,
                    };
                    if let Some(why) = found.as_ref().map_or_else(told, |_| Some(None)) {
                        remember(&whose, why);
                    }
                    drop(reply.send(found.map_err(|error| Failure::new(&error, search_failed(whose.0, &error)))));
                }));
            }
        }));
        Some(web)
    }
}

fn search_failed(provider: Provider, error: &BrainError) -> String {
    match error {
        BrainError::PrivateQuestion => say!("Bu kişisel bir soru, internete göndermedim.", "This is a personal question, so I didn't send it to the internet."),
        BrainError::Refused(_) if matches!(provider, Provider::Gemini | Provider::Xai) => say!("Bu sağlayıcıda aramayı tek sorguyla sınırlayamadığım için internete bakmadım.", "I can't keep this provider to a single search, so I didn't look on the internet."),
        BrainError::Refused(why) if why.contains("before it can decline") => say!("Bu model soruyu görmeden internette arıyor. Ayarlar'da Beyin sayfasından başka bir model seç.", "This model searches the internet before it has looked at the question. Choose another one in Settings, on the Brain page."),
        BrainError::Refused(_) => say!("Bu soruya internette bir cevap bulamadım.", "I couldn't find an answer to this on the internet."),
        BrainError::CutOff => say!("İnternetteki aramanın yanıtı yarıda kaldı.", "The internet search was cut off halfway."),
        _ => explain_on_the_phone(provider, error.trouble()),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use serde_json::{Value, json};

    use super::*;

    const KEY: &str = "invented-key-of-somebody";

    #[tokio::test]
    async fn neither_helper_thoughts_nor_searches_can_spend_outside_the_request() {
        use freefall::web::Purpose;
        use tokio::sync::{oneshot, watch};
        let purse = Purse::new(Limits { request: 0, day: DOLLAR }, 0);
        let endpoint = Endpoint { base: "http://127.0.0.1:1/v1".into(), key: None, model: "test".into(), effort: None };
        let mut searcher = Searcher::new(&Thinker::Metered(endpoint, purse, Provider::OpenAi)).expect("searcher");
        for purpose in [Purpose::Think, Purpose::Search] {
            let error = searcher.answer(purpose, "rooms".into(), oneshot::channel().0, watch::Sender::new(String::new())).await.expect_err("empty purse");
            assert!(matches!(Failure::new(&error, String::new()), Failure::Spent(_)), "{error}");
        }
    }

    /// Answers one caller with this and tells what he sent.
    fn server(status: &'static str, body: Value) -> (u16, std::thread::JoinHandle<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let port = listener.local_addr().expect("an address").port();
        let asked = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("a caller");
            let (mut request, mut part) = (Vec::new(), [0; 1024]);
            while !request.windows(4).any(|bytes| bytes == b"\r\n\r\n") {
                let count = stream.read(&mut part).expect("a request");
                request.extend_from_slice(&part[..count]);
            }
            let body = body.to_string();
            write!(stream, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).expect("an answer");
            String::from_utf8_lossy(&request).to_lowercase()
        });
        (port, asked)
    }

    fn checked(provider: &str, key: &str, port: u16) -> Value {
        let (tell, told) = channel();
        assert!(check_key(provider, Some(key), Some(port), Language::Turkish, move |line| tell.send(line.to_owned()).expect("the test listens")));
        let line = told.recv_timeout(Duration::from_secs(30)).expect("a line");
        assert!(told.recv_timeout(Duration::from_millis(100)).is_err() && !line.contains(KEY), "{line}");
        serde_json::from_str(&line).expect("json")
    }

    #[test]
    fn a_typed_key_brings_the_models_and_is_not_kept() {
        let of_claude = |id: &str| json!({ "type": "model", "id": id, "display_name": "Claude", "created_at": "2026-12-01T00:00:00Z", "deprecated_at": null, "retires_at": null, "line": null, "capabilities": null, "max_input_tokens": null, "max_tokens": null });
        let list = json!({ "data": [of_claude("claude-opus-5-6"), of_claude("claude-haiku-5-5-20261001"), of_claude("claude-sonnet-5-5")], "has_more": false, "first_id": null, "last_id": null });
        let (port, asked) = server("200 OK", list);
        assert_eq!(checked("claude_key", KEY, port), json!({ "type": "models", "models": ["claude-opus-5-6", "claude-haiku-5-5"], "efforts": { "claude-opus-5-6": ["low", "medium", "high", "xhigh", "max"], "claude-haiku-5-5": ["low", "medium", "high", "xhigh", "max"] } }));
        let asked = asked.join().expect("one question");
        assert!(asked.starts_with("get /v1/models") && asked.contains(&format!("authorization: bearer {KEY}")), "{asked}");
        let (port, asked) = server("200 OK", json!({ "data": [{ "id": "models/gemini-3" }, { "id": "gemini-4" }, { "id": "models/gemini-embedding-2" }, { "id": "gemini-3-image" }] }));
        assert_eq!(checked("gemini", KEY, port), json!({ "type": "models", "models": ["gemini-3", "gemini-4"], "efforts": { "gemini-3": ["low", "medium", "high"], "gemini-4": ["low", "medium", "high"] } }));
        assert!(asked.join().expect("one question").contains(&format!("authorization: bearer {KEY}")));
        assert!(locked(&super::KEY).is_none(), "it is only looked at");
    }

    #[test]
    fn a_typed_key_that_is_refused_is_explained() {
        let error = json!({ "type": "error", "error": { "type": "authentication_error", "message": format!("invalid x-api-key {KEY}") } });
        for (provider, name) in [("claude_key", "Claude"), ("xai", "xAI")] {
            let (port, _) = server("401 Unauthorized", error.clone());
            assert_eq!(checked(provider, KEY, port), json!({ "type": "refused", "kind": "status", "status": 401, "text": format!("{name} anahtarını kabul etmedi. Ayarlar'da Beyin sayfasından anahtarına bak.") }));
        }
        // nobody listens at this port any more
        let (port, asked) = server("200 OK", json!({}));
        drop(std::net::TcpStream::connect(("127.0.0.1", port)).and_then(|mut stream| stream.write_all(b"x\r\n\r\n")));
        drop(asked.join());
        assert_eq!(checked("openai", KEY, port), json!({ "type": "refused", "kind": "unreachable", "status": null, "text": "OpenAI'ye ulaşamadım. Telefonun internete bağlı mı?" }));
        // what cannot be a key goes to nobody
        assert_eq!(checked("claude_key", "no\nkey", port)["status"], 401);
        assert!(!check_key("ollama", Some(KEY), None, Language::Turkish, |_| panic!("nothing is told")) && !check_key("claude_plan", Some(KEY), None, Language::Turkish, |_| panic!("nothing is told")));
    }
}
