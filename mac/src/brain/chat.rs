//! Models other than the owner's Claude plan, through the one interface nearly all of them speak: OpenAI's chat completions
//! with a streamed answer. They remember nothing, so the text of the talk and its latest picture go with every question.

#[cfg(feature = "direct")]
mod search;

use std::collections::HashSet;
use std::sync::{LazyLock, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use reqwest::{Client, RequestBuilder, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tracing::warn;

#[cfg(feature = "direct")]
use super::{price, purse::{Held, Purse}};
use super::{BrainError, SILENCE, take_line, take_rest};
use crate::core::provider::{self, Effort, Secret, Trouble};
#[cfg(feature = "direct")]
use crate::core::provider::{Offered, Provider};

/// In the place of a picture that was sent before.
const GONE: &str = "[there was a picture here]";
/// In the place of one that this model cannot see.
const UNSEEN: &str = "[you cannot see pictures: go on with the names of the list]";
const TIME_TO_CONNECT: Duration = Duration::from_secs(5);
/// Until the server begins its answer. Ollama loads a model before that and gives itself five minutes for it (its envconfig/config.go, read 2026-12-28).
const TIME_TO_BEGIN: Duration = Duration::from_secs(300);
/// For the words of a refusal. Its status is there already and says the most important.
const TIME_TO_EXPLAIN: Duration = Duration::from_secs(2);
/// Waiting longer helps nobody who is waiting for his phone.
pub(super) const PAUSES: [Duration; 2] = [Duration::from_millis(300), Duration::from_millis(1200)];

/// The status of an error that comes in the middle of an answer without one.
const UNSAID: u16 = 500;

/// Where a model is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// Up to and without "/chat/completions".
    pub base: String,
    /// None for one that runs on this Mac.
    pub key: Option<Secret>,
    pub model: String,
    /// How much it is told to think. Models that cannot think refuse such a question, and are asked once more without. `None`: it is not told.
    pub effort: Option<Effort>,
}

impl Endpoint {
    /// How much it is told to think after all: nothing any more once it has refused to hear this.
    pub fn told(&self) -> Option<Effort> {
        self.effort.filter(|effort| !self.refuses(*effort))
    }

    fn refuses(&self, effort: Effort) -> bool {
        refused().contains(&(self.base.clone(), self.model.clone(), effort))
    }

    fn has_refused(&self, effort: Effort) {
        refused().insert((self.base.clone(), self.model.clone(), effort));
    }
}

/// Without a purse there is nothing to hold.
#[cfg(not(feature = "direct"))]
enum Held {}

/// So much is held for an answer, and it is told to end there. Only OpenAI promises that; with the others it is an estimate, and what it really cost is counted.
#[cfg(feature = "direct")]
const LONGEST_ANSWER: u64 = 8_000;
#[cfg(feature = "direct")]
pub(super) const LEAST_ANSWER: u64 = 1_000;
/// Of a picture. A guess: the providers count them each in their own way.
#[cfg(feature = "direct")]
const PICTURE: u64 = 4_784;
/// So long the end of an answer is waited for that nobody listens to any more, because what it cost stands there.
#[cfg(feature = "direct")]
const REST_OF_ANSWER: Duration = Duration::from_secs(60);

#[derive(Deserialize)]
struct Chunk {
    #[serde(default)]
    choices: Vec<Choice>,
    #[cfg(feature = "direct")]
    usage: Option<Value>,
    error: Option<Value>,
}

#[derive(Deserialize)]
struct Choice {
    #[serde(default)]
    delta: Delta,
    finish_reason: Option<String>,
}

#[derive(Deserialize, Default)]
struct Delta {
    content: Option<String>,
}

#[derive(Deserialize)]
struct Models {
    data: Vec<Model>,
}

#[derive(Deserialize)]
struct Model {
    id: String,
    /// Only OpenRouter tells these two.
    #[cfg(feature = "direct")]
    endpoints: Option<Vec<String>>,
    #[cfg(feature = "direct")]
    reasoning: Option<Reasoning>,
}

#[cfg(feature = "direct")]
#[derive(Deserialize)]
struct Reasoning {
    /// Without any it takes all of them.
    supported_efforts: Option<Vec<Value>>,
}

pub struct Chat {
    client: Client,
    endpoint: Endpoint,
    messages: Vec<Value>,
    /// The form the answers have to have, if any.
    form: Option<Value>,
    answer: Option<Answer>,
    /// What has come of the lines nobody has taken yet, for whoever says the opening of a long answer before its end (`core::action::opening`).
    written: watch::Sender<String>,
    #[cfg(feature = "direct")]
    purse: Option<(Purse, provider::Provider)>,
}

/// The answer that begins, and what is held for it.
type Begun = (Response, Option<Held>);

/// A question on its way. It goes on while nobody waits for it, and whoever drops it hangs up.
struct Asked(JoinHandle<Result<Begun, BrainError>>);

impl Drop for Asked {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// An answer that is still coming in.
struct Answer {
    /// Until the server begins to answer.
    asked: Option<Asked>,
    /// From then on.
    response: Option<Response>,
    /// What has arrived but is not a whole event yet.
    raw: Vec<u8>,
    /// Text that is not a whole line yet.
    pending: String,
    written: watch::Sender<String>,
    all: String,
    is_over: bool,
    held: Option<Held>,
    /// How it is asked, the same way again if it broke off before its first word.
    vision: Vision,
    /// It was asked for once more already.
    is_again: bool,
    /// Something of it came, if only its thinking, which may be paid for.
    #[cfg(feature = "direct")]
    has_begun: bool,
    /// What it has cost so far, as the provider told last. It counts only once the answer has come to its end.
    #[cfg(feature = "direct")]
    told: Option<u64>,
    /// Only the end of it is heard, for what it cost.
    #[cfg(feature = "direct")]
    is_rest: bool,
}

impl Chat {
    /// With `schema` every answer is JSON as it describes it.
    pub fn new(endpoint: Endpoint, instructions: &str, schema: Option<&str>) -> Result<Self, BrainError> {
        let read = |schema: &str| serde_json::from_str::<Value>(schema).map_err(|error| BrainError::Refused(format!("no schema: {error}")));
        let form = schema.map(read).transpose()?.map(|schema| json!({ "type": "json_schema", "json_schema": { "name": "form", "strict": true, "schema": schema } }));
        Ok(Self { client: client()?, endpoint, messages: vec![json!({ "role": "system", "content": instructions })], form, answer: None, written: watch::Sender::new(String::new()), #[cfg(feature = "direct")] purse: None })
    }

    /// Asks only as long as there is enough in it.
    #[cfg(feature = "direct")]
    pub fn out_of(self, purse: &Purse, provider: provider::Provider) -> Self {
        Self { purse: Some((purse.clone(), provider)), ..self }
    }

    /// Holds what the question may cost, and has the provider tell at the end what it did cost.
    #[cfg(feature = "direct")]
    fn hold(&self, body: &mut Value) -> Result<Option<Held>, BrainError> {
        let Some((purse, provider)) = &self.purse else { return Ok(None) };
        // no token is shorter than a byte, and a picture is told in tokens and not in its letters
        let letters = |message: &Value| message["content"].as_str().or_else(|| message["content"][0]["text"].as_str()).map_or(0, str::len) as u64;
        let pictures: usize = self.messages.iter().filter_map(|message| message["content"].as_array()).map(|parts| parts.len().saturating_sub(1)).sum();
        let size = self.messages.iter().map(letters).sum::<u64>() + self.form.as_ref().map_or(0, |form| form.to_string().len() as u64) + PICTURE * pictures as u64;
        let held = purse.hold(price::UNKNOWN.question(size), price::UNKNOWN.answer(size), LEAST_ANSWER, self.endpoint.effort.unwrap_or(Effort::Low).room(LONGEST_ANSWER))?;
        body["stream_options"] = json!({ "include_usage": true });
        // OpenAI counts into it what it thinks before the answer (developers.openai.com, api/reference/resources/chat, read 2026-12-28) and refuses the older name with
        // models that think. The others do not say which name they take, so they get the one that all of these interfaces began with
        let longest = if *provider == provider::Provider::OpenAi { "max_completion_tokens" } else { "max_tokens" };
        body[longest] = json!(held.answer);
        if *provider == Provider::OpenRouter {
            // the server that begins to answer first, and then always the same one: it still knows the instructions and the talk
            // (openrouter.ai/docs, provider-selection and prompt-caching, read 2026-12-29)
            body["provider"] = json!({ "sort": "latency" });
            body["session_id"] = json!(session());
            // only Claude has to be told to keep them
            if self.endpoint.model.contains("anthropic/") {
                body["cache_control"] = json!({ "type": "ephemeral" });
            }
        }
        Ok(Some(held))
    }

    #[cfg(not(feature = "direct"))]
    fn hold(&self, _: &mut Value) -> Result<Option<Held>, BrainError> {
        Ok(None)
    }

    /// Only sends the question off. Whoever waited here until the server began to answer would not hear meanwhile that the owner goes
    /// on speaking. What went wrong is told by `next_line`.
    pub fn ask(&mut self, message: &str, picture: Option<&[u8]>) {
        self.ask_with_pictures(message, picture.as_slice());
    }

    pub fn ask_with_pictures(&mut self, message: &str, pictures: &[&[u8]]) {
        let body = self.question(message, pictures);
        self.begin(body, Vision::Optional, None);
    }

    #[cfg(feature = "direct")]
    pub(super) fn inspect(&mut self, message: &str, pictures: Vec<String>) -> Result<(), BrainError> {
        if is_blind(&self.endpoint) {
            return Err(BrainError::Unseen);
        }
        let mut parts = vec![json!({ "type": "text", "text": message })];
        parts.extend(pictures.into_iter().map(image));
        let body = self.body(Value::Array(parts));
        self.begin(body, Vision::Required, None);
        Ok(())
    }

    /// `again`: the answer before broke off without a word, and this one is asked for after so long.
    fn begin(&mut self, mut body: Value, vision: Vision, again: Option<Duration>) {
        let held = self.hold(&mut body);
        let (client, endpoint) = (self.client.clone(), self.endpoint.clone());
        let asked = Asked(tokio::spawn(async move {
            if let Some(pause) = again {
                tokio::time::sleep(pause).await;
            }
            send(client, endpoint, body, held?, vision).await
        }));
        self.answer = Some(Answer { asked: Some(asked), response: None, raw: Vec::new(), pending: String::new(), written: self.written.clone(), all: String::new(), is_over: false, held: None, vision, is_again: again.is_some(), #[cfg(feature = "direct")] has_begun: false, #[cfg(feature = "direct")] told: None, #[cfg(feature = "direct")] is_rest: false });
    }

    fn question(&mut self, message: &str, pictures: &[&[u8]]) -> Value {
        self.keep_answer();
        let pictures = if is_blind(&self.endpoint) {
            self.forget_old_pictures(UNSEEN);
            &[]
        } else {
            pictures
        };
        let content = if pictures.is_empty() {
            json!(message)
        } else {
            self.forget_old_pictures(GONE);
            let text = json!({ "type": "text", "text": message });
            Value::Array([text].into_iter().chain(pictures.iter().map(|jpeg| image(BASE64.encode(jpeg)))).collect())
        };
        self.body(content)
    }

    fn body(&mut self, content: Value) -> Value {
        self.messages.push(json!({ "role": "user", "content": content }));
        self.request()
    }

    /// The talk as it stands, to be answered.
    fn request(&self) -> Value {
        let mut body = json!({ "model": self.endpoint.model, "messages": self.messages, "stream": true });
        if let Some(effort) = self.endpoint.told() {
            body[EFFORT] = json!(effort.name());
        }
        if let Some(form) = &self.form {
            body["response_format"] = form.clone();
        }
        body
    }

    /// Of an earlier question with a picture only the words go along. A plain text is understood by those, too, that take no list of parts.
    fn forget_old_pictures(&mut self, instead: &str) {
        without_pictures(&mut self.messages, instead);
    }

    pub fn written(&self) -> watch::Receiver<String> {
        self.written.subscribe()
    }

    pub async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        loop {
            let Some(answer) = &mut self.answer else { return Ok(None) };
            let line = match answer.next_line().await {
                Err(error) if answer.may_be_asked_again(&error) => {
                    warn!(%error, model = self.endpoint.model, "the answer broke off before its first word, and is asked for again");
                    let vision = answer.vision;
                    // the stream ends with the error; what is held for it is free before the next is held. What came of it before, if only its
                    // thinking, may have cost more than its question, and nobody tells how much
                    answer.is_over = true;
                    #[cfg(feature = "direct")]
                    if let Some(held) = &mut answer.held
                        && !answer.has_begun
                    {
                        held.count_question();
                    }
                    self.answer = None;
                    self.begin(self.request(), vision, Some(pause(&error, PAUSES[0])));
                    continue;
                }
                line => line?,
            };
            if line.is_none() {
                self.keep_answer();
            }
            return Ok(line);
        }
    }

    /// The whole answer, for whoever has no use for half of it.
    pub async fn whole(&mut self) -> Result<String, BrainError> {
        let mut lines = Vec::new();
        while let Some(line) = self.next_line().await? {
            lines.push(line);
        }
        Ok(lines.join("\n"))
    }

    /// The model has to know what it has said, also if nobody heard it to the end.
    fn keep_answer(&mut self) {
        if let Some(mut answer) = self.answer.take().filter(|answer| !answer.all.is_empty()) {
            self.messages.push(json!({ "role": "assistant", "content": std::mem::take(&mut answer.all) }));
        }
    }
}

/// Of an answer that nobody listens to any more the end is still heard, for as long as this program goes on: what it cost stands there.
#[cfg(feature = "direct")]
impl Drop for Answer {
    fn drop(&mut self) {
        // without a program to hear it in, it counts as much as it may have cost
        let (false, Ok(program)) = (self.is_over || self.is_rest || self.held.is_none(), tokio::runtime::Handle::try_current()) else { return };
        let mut rest = Self { asked: None, response: self.response.take(), raw: std::mem::take(&mut self.raw), pending: String::new(), written: watch::Sender::new(String::new()), all: String::new(), is_over: false, held: self.held.take(), vision: self.vision, is_again: true, has_begun: self.has_begun, told: self.told, is_rest: true };
        program.spawn(async move { tokio::time::timeout(REST_OF_ANSWER, async { while let Ok(Some(_)) = rest.next_line().await {} }).await });
    }
}

impl Answer {
    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        loop {
            if let Some(line) = take_line(&mut self.pending) {
                return Ok(Some(line));
            }
            if self.is_over {
                return Ok(take_rest(&mut self.pending));
            }
            let Some(response) = &mut self.response else {
                self.begin().await?;
                continue;
            };
            match tokio::time::timeout(SILENCE, response.chunk()).await.map_err(|_| BrainError::Silent)?.map_err(stopped)? {
                Some(bytes) => self.raw.extend(bytes),
                // a line that broke looks the same as an answer that is over, so what was told until then is not taken for all of it
                None => (self.is_over, self.held) = (true, None),
            }
            while let Some(end) = self.raw.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = self.raw.drain(..=end).collect();
                self.take(String::from_utf8_lossy(&line).trim())?;
            }
        }
    }

    /// Whether it broke off before its first word, for a reason that asking again may mend, and was not asked for again yet. OpenRouter says 200 before
    /// the model has begun, and a model that fails after that says so in the stream: "treat a 200 carrying an error chunk with no content as a failure,
    /// not a success" (openrouter.ai/docs/api-reference/streaming, "Errors after the response is committed", read 2026-12-30). Nothing of it was said
    /// or carried out, so nothing happens twice. A refusal before the stream is asked again by `send` already.
    fn may_be_asked_again(&self, error: &BrainError) -> bool {
        !self.is_again && self.response.is_some() && self.all.is_empty() && matches!(error, BrainError::Status { .. }) && error.trouble().may_pass()
    }

    /// The provider says that it is over, so what it told of the cost is all of it.
    fn end(&mut self) {
        self.is_over = true;
        #[cfg(feature = "direct")]
        if let (Some(mut held), Some(cost)) = (self.held.take(), self.told) {
            held.counts = cost;
        }
    }

    /// Waits until the server begins to answer, but not forever.
    async fn begin(&mut self) -> Result<(), BrainError> {
        let begun = match self.asked.as_mut() {
            Some(Asked(asked)) => match tokio::time::timeout(TIME_TO_BEGIN, asked).await {
                Ok(begun) => begun.unwrap_or_else(|error| Err(BrainError::Stopped(error.to_string()))),
                Err(_) => Err(BrainError::Silent),
            },
            None => Err(BrainError::Stopped("nothing was asked".into())),
        };
        self.asked = None;
        self.is_over = begun.is_err();
        let (response, held) = begun?;
        (self.response, self.held) = (Some(response), held);
        Ok(())
    }

    /// One line of the stream: "data: {…}", "data: [DONE]", or a sign of life.
    fn take(&mut self, line: &str) -> Result<(), BrainError> {
        let Some(data) = line.strip_prefix("data:").map(str::trim) else { return Ok(()) };
        if data == "[DONE]" {
            self.end();
            return Ok(());
        }
        let Ok(chunk) = serde_json::from_str::<Chunk>(data) else { return Ok(()) };
        if let Some(error) = chunk.error {
            // an error in the stream is a refusal like any other; its words may name the account, so they stay out
            let status = error.get("code").and_then(Value::as_u64).and_then(|code| u16::try_from(code).ok()).unwrap_or(UNSAID);
            let trouble = provider::refusal(status, &error.to_string(), None);
            return Err(BrainError::Status { status, body: String::new(), trouble });
        }
        #[cfg(feature = "direct")]
        {
            self.has_begun = true;
            if let Some(cost) = chunk.usage.as_ref().and_then(price::told) {
                self.told = Some(cost);
            }
        }
        // half a line must not be carried out
        if chunk.choices.iter().any(|choice| choice.finish_reason.as_deref() == Some("length")) {
            self.pending.clear();
            return Err(BrainError::CutOff);
        }
        for text in chunk.choices.into_iter().filter_map(|choice| choice.delta.content) {
            self.pending += &text;
            self.all += &text;
            self.written.send_replace(self.pending.clone());
        }
        Ok(())
    }
}

const EFFORT: &str = "reasoning_effort";

/// Which models cannot see a picture, by where they are asked and their name, for as long as this program runs.
fn blind() -> MutexGuard<'static, HashSet<(String, String)>> {
    static KNOWN: LazyLock<Mutex<HashSet<(String, String)>>> = LazyLock::new(Mutex::default);
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

fn is_blind(endpoint: &Endpoint) -> bool {
    blind().contains(&(endpoint.base.clone(), endpoint.model.clone()))
}

/// Of a question with a picture only the words stay. Whether there was one.
fn without_pictures(messages: &mut [Value], instead: &str) -> bool {
    let mut had_one = false;
    for message in messages {
        if let Some(text) = message["content"][0]["text"].as_str() {
            message["content"] = json!(format!("{text}\n{instead}"));
            had_one = true;
        }
    }
    had_one
}

/// One name for all talks since this program was started, so that OpenRouter brings each of them to a server that knows the instructions already. It says nothing of him.
#[cfg(feature = "direct")]
fn session() -> &'static str {
    static NAME: LazyLock<String> = LazyLock::new(|| format!("{:032x}", rand::random::<u128>()));
    &NAME
}

/// Which models do not take that they are to think so much or so little, by where they are asked and their name, for as long as this program runs. Each level by itself:
/// some take "high" and refuse "low", and whoever does the request is told another one than whoever listens beside it.
fn refused() -> MutexGuard<'static, HashSet<(String, String, Effort)>> {
    static KNOWN: LazyLock<Mutex<HashSet<(String, String, Effort)>>> = LazyLock::new(Mutex::default);
    KNOWN.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What is held for a question while it is asked, once or again.
struct Tries {
    #[cfg(feature = "direct")]
    held: Option<Held>,
    #[cfg(feature = "direct")]
    question: u64,
}

#[cfg(feature = "direct")]
impl Tries {
    fn new(held: Option<Held>) -> Self {
        Self { question: held.as_ref().map_or(0, |held| held.counts), held }
    }

    /// Whoever was reached and said nothing may have read all of it, and is paid for that.
    fn lost(&mut self, may_be_paid: bool) {
        if let Some(held) = &mut self.held {
            held.counts = if may_be_paid { self.question } else { 0 };
        }
    }

    fn again(&mut self) -> Result<(), BrainError> {
        if let Some(held) = &mut self.held {
            held.count_lost()?;
            held.counts = self.question;
        }
        Ok(())
    }

    /// What it costs is told at its end only.
    fn begun(mut self) -> Option<Held> {
        if let Some(held) = &mut self.held {
            held.count_all();
        }
        self.held
    }
}

#[cfg(not(feature = "direct"))]
impl Tries {
    fn new(_: Option<Held>) -> Self {
        Self {}
    }

    fn lost(&mut self, _: bool) {}

    fn again(&mut self) -> Result<(), BrainError> {
        Ok(())
    }

    fn begun(self) -> Option<Held> {
        None
    }
}

fn image(jpeg: String) -> Value {
    json!({ "type": "image_url", "image_url": { "url": format!("data:image/jpeg;base64,{jpeg}") } })
}

#[derive(Clone, Copy)]
enum Vision {
    Optional,
    #[cfg(feature = "direct")]
    Required,
}

async fn send(client: Client, endpoint: Endpoint, mut body: Value, held: Option<Held>, vision: Vision) -> Result<Begun, BrainError> {
    let mut pauses = PAUSES.iter();
    let mut held = Tries::new(held);
    loop {
        let request = client.post(format!("{}/chat/completions", endpoint.base)).json(&body);
        let (error, may_pass, may_be_paid) = match signed(request, endpoint.key.as_ref()).send().await {
            Ok(response) if response.status().is_success() => return Ok((response, held.begun())),
            Ok(response) => {
                let error = refusal(response).await;
                // a model that cannot think does not like to be told how much, and nobody has to have examined it before
                if matches!(&error, BrainError::Status { status: 400 | 422, body, .. } if body.contains("reasoning"))
                    && let Some(effort) = endpoint.effort
                    && body.as_object_mut().is_some_and(|body| body.remove(EFFORT).is_some())
                {
                    endpoint.has_refused(effort);
                    continue;
                }
                // "No endpoints found that support image input" comes with a 404, as if there were no such model
                if matches!(&error, BrainError::Status { status: 400 | 404 | 422, body, .. } if body.to_lowercase().contains("image"))
                    && body["messages"].as_array_mut().is_some_and(|messages| without_pictures(messages, UNSEEN))
                {
                    blind().insert((endpoint.base.clone(), endpoint.model.clone()));
                    match vision {
                        Vision::Optional => continue,
                        #[cfg(feature = "direct")]
                        Vision::Required => {
                            held.lost(false);
                            return Err(BrainError::Unseen);
                        }
                    }
                }
                let may_pass = error.trouble().may_pass();
                (error, may_pass, false)
            }
            Err(error) => {
                let may_be_paid = !error.is_connect();
                (stopped(error), true, may_be_paid)
            }
        };
        held.lost(may_be_paid);
        match pauses.next().filter(|_| may_pass) {
            Some(least) => {
                held.again()?;
                warn!(%error, model = endpoint.model, "asking the model again");
                tokio::time::sleep(pause(&error, *least)).await;
            }
            None => return Err(error),
        }
    }
}

/// One for all talks, so that a new one goes on over the line that is open already. It goes nowhere else, whatever the server answers.
fn client() -> Result<Client, BrainError> {
    static SHARED: OnceLock<Client> = OnceLock::new();
    if let Some(client) = SHARED.get() {
        return Ok(client.clone());
    }
    let client = Client::builder().connect_timeout(TIME_TO_CONNECT).redirect(reqwest::redirect::Policy::none()).build().map_err(stopped)?;
    Ok(SHARED.get_or_init(|| client).clone())
}

fn signed(request: RequestBuilder, key: Option<&Secret>) -> RequestBuilder {
    if let Some(key) = key { request.bearer_auth(key.reveal()) } else { request }
}

/// As long as the provider asked for, if that is short (`Trouble::may_pass`), and never less than `least`: nobody waits longer for his phone.
fn pause(error: &BrainError, least: Duration) -> Duration {
    match error.trouble() {
        Trouble::Wait { seconds: Some(seconds) } => Duration::from_secs(seconds).max(least),
        _ => least,
    }
}

fn stopped(error: reqwest::Error) -> BrainError {
    BrainError::Stopped(error.without_url().to_string())
}

async fn refusal(response: Response) -> BrainError {
    let status = response.status().as_u16();
    let retry_after = response
        .headers()
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok())
        .or_else(|| {
            // OpenRouter's reset is milliseconds since 1970; how long that is from now is the wait
            let reset = response.headers().get("x-ratelimit-reset")?.to_str().ok()?.trim().parse::<u64>().ok()?;
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
            Some(reset.saturating_sub(now) / 1000)
        });
    // whoever refuses a key likes to repeat it; the body is read for its documented fields and kept out of the log
    let body = tokio::time::timeout(TIME_TO_EXPLAIN, response.text()).await.map(Result::unwrap_or_default).unwrap_or_default();
    let trouble = provider::refusal(status, &body, retry_after);
    // A provider can quote any part of the question. Keep only the two hints used for retries.
    let lower = body.to_lowercase();
    let body = ["reasoning", "image"].into_iter().filter(|hint| lower.contains(hint)).collect::<Vec<_>>().join(" ");
    BrainError::Status { status, body, trouble }
}

/// Opens the line to a provider before there is a question, without a key and whatever is answered.
#[cfg(feature = "direct")]
pub async fn dial(base: &str) -> Result<(), BrainError> {
    client()?.head(base).timeout(SILENCE).send().await.map(drop).map_err(stopped)
}

/// What a server offers. With a key this also finds out whether the key is right.
pub async fn models(base: &str, key: Option<&Secret>) -> Result<Vec<String>, BrainError> {
    // Gemini lists "models/gemini-3" and calls it "gemini-3" everywhere else
    Ok(listed(base, key).await?.into_iter().map(|model| model.id.trim_start_matches("models/").to_owned()).collect())
}

/// Of these the ones that can be talked to, and how much each can be told to think.
#[cfg(feature = "direct")]
pub async fn offered(provider: Provider, base: &str, key: &Secret) -> Result<Vec<Offered>, BrainError> {
    let all = [Effort::Low, Effort::Medium, Effort::High, Effort::Xhigh, Effort::Max];
    Ok(listed(base, Some(key)).await?.into_iter().filter_map(|model| {
        let id = model.id.trim_start_matches("models/").to_owned();
        if provider != Provider::OpenRouter {
            return provider::is_for_talking(provider, &id).then(|| Offered { efforts: provider::efforts(provider, &id), id });
        }
        // OpenRouter says it of each. What ends in ":batch" is answered hours later
        let is_for_talking = !id.ends_with(":batch") && model.endpoints.as_ref().is_none_or(|ways| ways.iter().any(|way| way.ends_with("/chat/completions")));
        let mut efforts = model.reasoning.map_or_else(Vec::new, |reasoning| reasoning.supported_efforts.map_or(all.to_vec(), |names| names.into_iter().filter_map(|name| serde_json::from_value(name).ok()).collect()));
        efforts.sort_unstable();
        is_for_talking.then_some(Offered { id, efforts })
    }).collect())
}

async fn listed(base: &str, key: Option<&Secret>) -> Result<Vec<Model>, BrainError> {
    let client = client()?;
    let get = async |path: &str| {
        let response = signed(client.get(format!("{base}/{path}")).timeout(SILENCE), key).send().await.map_err(stopped)?;
        if response.status().is_success() { Ok(response) } else { Err(refusal(response).await) }
    };
    // OpenRouter shows its models to everybody, so there the key is asked about itself
    if base.contains("openrouter.ai") {
        get("key").await?;
    }
    let models: Models = get("models").await?.json().await.map_err(|error| BrainError::Refused(format!("no list of models: {}", error.without_url())))?;
    Ok(models.data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::sync::Notify;

    /// Answers one request after the other with these texts and hands over what was asked.
    pub(super) async fn server(answers: Vec<String>) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        server_at(answers, usize::MAX, Duration::ZERO).await
    }

    /// The same in pieces of so many bytes, with this pause after each.
    pub(super) async fn server_at(answers: Vec<String>, piece: usize, pause: Duration) -> (String, tokio::task::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
        let asked = tokio::spawn(async move {
            let mut asked = Vec::new();
            for answer in answers {
                let (mut stream, _) = listener.accept().await.expect("a caller");
                let mut request = Vec::new();
                let mut buffer = [0; 4096];
                loop {
                    let count = stream.read(&mut buffer).await.expect("a request");
                    request.extend_from_slice(&buffer[..count]);
                    let text = String::from_utf8_lossy(&request);
                    let length = text.lines().find_map(|line| line.to_lowercase().strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0);
                    if text.split_once("\r\n\r\n").is_some_and(|(_, body)| body.len() >= length) {
                        break;
                    }
                }
                asked.push(String::from_utf8_lossy(&request).into_owned());
                for piece in answer.as_bytes().chunks(piece) {
                    // whoever has heard the end does not wait for more
                    if stream.write_all(piece).await.is_err() {
                        break;
                    }
                    if !pause.is_zero() {
                        tokio::time::sleep(pause).await;
                    }
                }
            }
            asked
        });
        (base, asked)
    }

    fn streamed(parts: &[&str]) -> String {
        let events: String = parts.iter().map(|part| format!("data: {}\n\n", json!({ "choices": [{ "delta": { "content": part } }] }))).collect();
        format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n: ping\n\n{events}data: [DONE]\n\n")
    }

    async fn lines(chat: &mut Chat) -> Vec<String> {
        let mut lines = Vec::new();
        while let Some(line) = chat.next_line().await.expect("a line") {
            lines.push(line);
        }
        lines
    }

    #[tokio::test]
    async fn no_reasoning_is_explicit_and_reasoning_chunks_are_not_actions() {
        let reply = concat!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"\",\"reasoning\":\".\"},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"OK\"},\"finish_reason\":null}]}\n\n",
            "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\ndata: [DONE]\n\n"
        );
        let (base, asked) = server(vec![reply.to_owned()]).await;
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), effort: Some(Effort::None) }, "rules", None).expect("a chat");
        chat.ask("Reply with only OK.", None);
        assert_eq!(lines(&mut chat).await, ["OK"]);
        assert!(asked.await.expect("asked")[0].contains(r#""reasoning_effort":"none""#));
    }

    #[test]
    fn only_the_last_picture_goes_with_the_talk() {
        let mut chat = Chat::new(Endpoint { base: "https://example.invalid/v1".into(), key: None, model: "some".into(), effort: None }, "rules", None).expect("a chat");
        chat.question("first", &[b"one"]);
        let second = chat.question("second", &[b"two"]);
        assert_eq!(second["messages"][1]["content"], format!("first\n{GONE}"));
        assert_eq!(second["messages"][2]["content"][1]["image_url"]["url"], format!("data:image/jpeg;base64,{}", BASE64.encode("two")));
        // a question without one is still about the last
        assert_eq!(chat.question("third", &[]).to_string().matches("data:image/jpeg").count(), 1);
        // several that were asked for together all go, and take the place of the one before
        assert_eq!(chat.question("fourth", &[b"one", b"two"]).to_string().matches("data:image/jpeg").count(), 2);
    }

    #[tokio::test]
    async fn lines_come_whole_and_the_talk_is_remembered() {
        let (base, asked) = server(vec![streamed(&["open \"Say", "at\"\nta", "p \"Alarm\"\n", "done"]), streamed(&["done \"ş\""])]).await;
        let mut chat = Chat::new(Endpoint { base, key: Some(Secret::new("secret")), model: "some".into(), effort: Some(Effort::Low) }, "rules", None).expect("a chat");
        chat.ask("alarm", None);
        assert_eq!(lines(&mut chat).await, ["open \"Sayat\"", "tap \"Alarm\"", "done"]);
        chat.ask("again", Some(b"jpeg"));
        assert_eq!(lines(&mut chat).await, ["done \"ş\""]);
        let asked = asked.await.expect("both were asked");
        assert!(asked[0].contains("authorization: Bearer secret") && asked[0].contains("rules") && asked[0].contains("reasoning_effort"));
        assert!(asked[1].contains("tap \\\"Alarm\\\"") && asked[1].contains("data:image/jpeg;base64,"));
    }

    #[tokio::test]
    async fn a_busy_server_is_asked_again_and_a_wrong_key_is_not() {
        let refused = |status: &str| format!("HTTP/1.1 {status}\r\nContent-Length: 4\r\nConnection: close\r\n\r\nnope");
        let (base, asked) = server(vec![refused("503 Service Unavailable"), streamed(&["done"])]).await;
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), effort: None }, "rules", None).expect("a chat");
        chat.ask("hi", None);
        assert_eq!(lines(&mut chat).await, ["done"], "the second time");
        assert_eq!(asked.await.expect("asked").len(), 2);
        let (base, asked) = server(vec![refused("401 Unauthorized")]).await;
        let mut chat = Chat::new(Endpoint { base, key: Some(Secret::new("wrong")), model: "some".into(), effort: Some(Effort::Low) }, "rules", None).expect("a chat");
        chat.ask("hi", None);
        assert!(matches!(chat.next_line().await, Err(BrainError::Status { status: 401, .. })));
        assert!(matches!(chat.next_line().await, Ok(None)), "it is told once");
        assert_eq!(asked.await.expect("asked").len(), 1);
    }

    /// A stream as OpenRouter sends it, which says 200 before the model has begun (its streaming guide, read 2026-12-30).
    fn events(events: &[Value]) -> String {
        let events: String = events.iter().map(|event| format!("data: {event}\n\n")).collect();
        format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n: OPENROUTER PROCESSING\n\n{events}")
    }

    /// How a model that fails after the 200 says so, and the stream ends.
    fn failed(code: u16, why: &str) -> Value {
        json!({ "error": { "code": code, "message": why }, "choices": [{ "index": 0, "delta": { "content": "" }, "finish_reason": "error" }] })
    }

    fn body_of(request: &str) -> &str {
        request.split_once("\r\n\r\n").map_or("", |(_, body)| body)
    }

    /// A plan of the owner's ended so after three steps that had worked (2026-12-30), and nobody was there to say it again.
    #[tokio::test]
    async fn an_answer_that_breaks_off_before_its_first_word_is_asked_for_again() {
        let (base, asked) = server(vec![events(&[failed(502, "Provider disconnected unexpectedly")]), streamed(&["tap 3\n", "done"]), streamed(&["done"])]).await;
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), effort: None }, "rules", None).expect("a chat");
        chat.ask("go on", None);
        assert_eq!(lines(&mut chat).await, ["tap 3", "done"]);
        chat.ask("and now", None);
        assert_eq!(lines(&mut chat).await, ["done"]);
        let asked = asked.await.expect("asked");
        assert_eq!(body_of(&asked[0]), body_of(&asked[1]), "the same question once more");
        let talk = body_of(&asked[2]);
        assert_eq!(talk.matches("go on").count(), 1, "and not twice in the talk: {talk}");
        assert!(talk.contains(r#""content":"tap 3\ndone""#), "what it answered is remembered: {talk}");
    }

    #[tokio::test]
    async fn what_has_begun_or_cannot_be_mended_is_not_asked_for_again() {
        let word = |text: &str| json!({ "choices": [{ "delta": { "content": text } }] });
        for (case, answers) in [
            // a step of it may be carried out already
            ("after a word", vec![events(&[word("tap 3\n"), failed(502, "Provider disconnected unexpectedly")])]),
            ("too long", vec![events(&[failed(400, "This endpoint's maximum context length is 131072 tokens")])]),
            ("twice", vec![events(&[failed(502, "Provider disconnected unexpectedly")]), events(&[failed(503, "No instances available")])]),
        ] {
            let count = answers.len();
            let (base, asked) = server(answers).await;
            let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), effort: None }, "rules", None).expect("a chat");
            chat.ask("go on", None);
            let error = loop {
                match chat.next_line().await {
                    Ok(Some(_)) => {}
                    Ok(None) => panic!("{case}: no error"),
                    Err(error) => break error,
                }
            };
            assert!(matches!(error, BrainError::Status { .. }), "{case}: {error}");
            let asked = tokio::time::timeout(Duration::from_secs(5), asked).await.unwrap_or_else(|_| panic!("{case}: asked fewer than {count} times"));
            assert_eq!(asked.expect("asked").len(), count, "{case}");
        }
    }

    #[tokio::test]
    async fn a_limit_that_lasts_is_asked_once_and_names_nobody() {
        let body = r#"{"error":{"message":"org invented-account reached its monthly limit","code":"organization_spend_limit_exceeded"}}"#;
        let answer = format!("HTTP/1.1 429 Too Many Requests\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let (base, asked) = server(vec![answer]).await;
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), effort: None }, "rules", None).expect("a chat");
        chat.ask("hi", None);
        let Err(error) = chat.next_line().await else { panic!("a refusal") };
        assert_eq!(asked.await.expect("asked").len(), 1, "asked once");
        assert!(!error.to_string().contains("invented-account"), "the log keeps kind and status: {error}");
        assert!(matches!(error.trouble(), Trouble::Limit { .. }));
    }

    #[tokio::test]
    async fn a_refusal_that_is_never_explained_is_told_all_the_same() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("a caller");
            stream.write_all(b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 40\r\n\r\n{").await.expect("a refusal");
            // the rest never comes, and the line stays open
            std::future::pending::<()>().await;
        });
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), effort: None }, "rules", None).expect("a chat");
        chat.ask("hi", None);
        let told = tokio::time::timeout(Duration::from_secs(5), chat.next_line()).await.expect("in time");
        assert!(matches!(told, Err(BrainError::Status { status: 401, .. })));
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_never_begins_its_answer_is_given_up_on() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.expect("a caller");
            let mut buffer = [0; 4096];
            while stream.read(&mut buffer).await.is_ok_and(|count| count > 0) {}
            std::future::pending::<()>().await;
        });
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), effort: None }, "rules", None).expect("a chat");
        chat.ask("hi", None);
        assert!(tokio::time::timeout(Duration::from_secs(290), chat.next_line()).await.is_err(), "a model that is being loaded is waited for");
        let told = tokio::time::timeout(Duration::from_secs(310), chat.next_line()).await.expect("a limit before the server begins");
        assert!(matches!(told, Err(BrainError::Silent)), "{told:?}");
        // it is told once, and nobody waits for that answer again
        assert!(matches!(tokio::time::timeout(Duration::from_secs(1), chat.next_line()).await, Ok(Ok(None))));
    }

    #[tokio::test]
    async fn nobody_waits_for_a_slow_server_and_a_question_that_is_dropped_hangs_up() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let base = format!("http://{}/v1", listener.local_addr().expect("an address"));
        let (came, hung_up) = (Arc::new(Notify::new()), Arc::new(Notify::new()));
        let told = (came.clone(), hung_up.clone());
        tokio::spawn(async move {
            // it never answers
            let (mut stream, _) = listener.accept().await.expect("a caller");
            let mut buffer = [0; 4096];
            while stream.read(&mut buffer).await.is_ok_and(|count| count > 0) {
                told.0.notify_one();
            }
            told.1.notify_one();
        });
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), effort: None }, "rules", None).expect("a chat");
        // returns at once, and the question goes out all the same
        chat.ask("hi", None);
        came.notified().await;
        drop(chat);
        tokio::time::timeout(Duration::from_secs(5), hung_up.notified()).await.expect("nobody is left on the line");
    }

    /// On the Mac nobody has to have examined it before. It refuses one level and not all of them.
    #[tokio::test]
    async fn a_model_that_refuses_to_think_so_much_is_asked_once_more_without() {
        let words = r#"{"error":{"message":"Unsupported value: 'reasoning_effort' does not support 'high' with this model.","type":"invalid_request_error"}}"#;
        let refused = format!("HTTP/1.1 400 Bad Request\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{words}", words.len());
        let (base, asked) = server(vec![refused, streamed(&["look"]), streamed(&["done"]), streamed(&["later"])]).await;
        let endpoint = |effort| Endpoint { base: base.clone(), key: None, model: "never-examined".into(), effort: Some(effort) };
        let mut mind = Chat::new(endpoint(Effort::High), "rules", None).expect("a chat");
        for answer in ["look", "done"] {
            mind.ask("go on", None);
            assert_eq!(lines(&mut mind).await, [answer]);
        }
        let mut listener = Chat::new(endpoint(Effort::Low), "rules", None).expect("a chat");
        listener.ask("tamam", None);
        assert_eq!(lines(&mut listener).await, ["later"]);
        let asked = asked.await.expect("asked");
        let told: Vec<Value> = asked.iter().map(|request| serde_json::from_str::<Value>(body_of(request)).expect("a question")[EFFORT].clone()).collect();
        assert_eq!(told, [json!("high"), Value::Null, Value::Null, json!("low")]);
    }

    /// OpenRouter answers so for DeepSeek and others that only read, as if there were no such model.
    #[tokio::test]
    async fn a_model_that_cannot_see_goes_on_without_the_picture() {
        let words = r#"{"error":{"message":"No endpoints found that support image input","code":404}}"#;
        let refused = format!("HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{words}", words.len());
        let (base, asked) = server(vec![refused, streamed(&["look"]), streamed(&["done"])]).await;
        let mut chat = Chat::new(Endpoint { base, key: None, model: "only-reads".into(), effort: Some(Effort::High) }, "rules", None).expect("a chat");
        for message in ["what is this", "and this"] {
            chat.ask(message, Some(b"jpeg"));
            assert!(chat.whole().await.is_ok(), "{message}");
        }
        let asked = asked.await.expect("asked");
        let pictures: Vec<bool> = asked.iter().map(|body| body.contains("image_url")).collect();
        assert_eq!(pictures, [true, false, false], "it is found out once");
        assert!(asked[1].contains(UNSEEN) && asked[2].contains(UNSEEN) && asked[0].contains(r#""reasoning_effort":"high""#));
    }

    /// What broke off may have cost its question. Whatever came of it before, if only its thinking, may have cost more, and nobody tells how much.
    #[cfg(feature = "direct")]
    #[tokio::test]
    async fn an_answer_that_broke_off_costs_its_question_only_if_nothing_of_it_came() {
        use crate::brain::{DOLLAR, Limits};
        let thought = json!({ "choices": [{ "delta": { "content": "", "reasoning": "The page shows" } }] });
        for (case, before, is_cheap) in [("at once", vec![], true), ("after thinking", vec![thought], false)] {
            let answered = events(&[json!({ "choices": [{ "delta": { "content": "done" } }] }), json!({ "choices": [], "usage": { "cost": 0.001 } })]) + "data: [DONE]\n\n";
            let broken: Vec<Value> = before.into_iter().chain([failed(502, "Provider disconnected unexpectedly")]).collect();
            let (base, asked) = server(vec![events(&broken), answered]).await;
            let purse = Purse::new(Limits { request: DOLLAR / 2, day: 5 * DOLLAR }, 0);
            let endpoint = Endpoint { base, key: None, model: "some".into(), effort: None };
            let mut chat = Chat::new(endpoint, "rules", None).expect("a chat").out_of(&purse, Provider::OpenRouter);
            chat.ask("go on", None);
            assert_eq!(lines(&mut chat).await, ["done"], "{case}: asked for again all the same");
            assert_eq!(asked.await.expect("asked").len(), 2, "{case}");
            // all that was held for the first is some cents, a third of what one request may cost
            let used = purse.used() as f64 / DOLLAR as f64;
            assert_eq!(used < 0.002, is_cheap, "{case}: {used} of a dollar");
        }
    }

    #[cfg(feature = "direct")]
    #[tokio::test]
    async fn an_attachment_is_never_retried_without_its_pictures() {
        let words = "No endpoints found that support image input: private-echo";
        let refused = format!("HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{words}", words.len());
        let (base, asked) = server(vec![refused]).await;
        let endpoint = Endpoint { base, key: None, model: "text".into(), effort: None };
        let mut chat = Chat::new(endpoint, "rules", None).expect("a chat");
        chat.inspect("read", vec!["/9gB".into()]).expect("first try");
        assert!(matches!(chat.whole().await, Err(BrainError::Unseen)));
        assert!(matches!(chat.inspect("read", vec!["/9gC".into()]), Err(BrainError::Unseen)));
        assert_eq!(asked.await.expect("asked").len(), 1);
    }

    /// The form is that of openrouter.ai/api/v1/models, read 2026-12-29.
    #[cfg(feature = "direct")]
    #[tokio::test]
    async fn only_models_that_can_be_talked_to_are_offered_with_what_they_can_be_told() {
        let chat = json!(["/api/v1/chat/completions", "/api/v1/responses"]);
        let list = json!({ "data": [
            { "id": "some/thinks", "endpoints": chat, "reasoning": { "mandatory": false, "supported_efforts": ["max", "high", "low", "none"], "default_effort": "high" } },
            { "id": "some/thinks:batch", "endpoints": chat },
            { "id": "some/takes-all", "endpoints": chat, "reasoning": { "supported_efforts": null } },
            { "id": "some/plain", "endpoints": chat },
            { "id": "some/draws", "endpoints": ["/api/v1/images"] }
        ] }).to_string();
        let answer = || format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{list}", list.len());
        let (base, _) = server(vec![answer()]).await;
        let found = offered(Provider::OpenRouter, &base, &Secret::new("invented")).await.expect("a list");
        assert_eq!(found.iter().map(|model| (model.id.as_str(), model.efforts.len())).collect::<Vec<_>>(), [("some/thinks", 4), ("some/takes-all", 5), ("some/plain", 0)]);
        assert_eq!(found[0].efforts, [Effort::None, Effort::Low, Effort::High, Effort::Max]);
        for (provider, model, is_for_talking) in [
            (Provider::OpenAi, "gpt-6.3-astra", true), (Provider::OpenAi, "gpt-6-codex", false), (Provider::OpenAi, "gpt-6-pro", false), (Provider::OpenAi, "text-embedding-4", false),
            (Provider::OpenAi, "gpt-realtime-2", false), (Provider::Gemini, "gemini-4-pro", true), (Provider::Gemini, "gemini-3-image", false), (Provider::Xai, "grok-5", true),
        ] {
            assert_eq!(provider::is_for_talking(provider, model), is_for_talking, "{model}");
        }
    }
}
