//! Claude, asked over HTTP with a key, for a phone that has no Claude Code (research_notes/2026-12-28-claude-directly.md). Anthropic's own
//! library speaks to the server. What it is told here only ever grows at its end: Sonnet 5.6 refuses a talk whose earlier part has changed,
//! and what was said before is read from the cache at a twentieth of the price.

mod search;

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use anthropic::types::messages::{
    Base64ImageSourceMediaType, CacheControl, ContentBlock, ContentBlockParam, EffortLevel, ImageBlockParam, JsonOutputFormat, Message, MessageCreateParams, MessageParam, MessageStreamEvent, OutputConfig, StopReason, TextBlockParam,
};
use anthropic::types::models::ModelListParams;
use anthropic::{ApiError, CallError, Client, StreamError};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::watch;
use tracing::instrument::WithSubscriber;
use tracing::subscriber::NoSubscriber;
use tracing::{info, warn};

use super::chat::PAUSES;
use super::price::{Prices, length, searches};
use super::purse::{Held, Purse};
use super::{BrainError, SILENCE, take_line, take_rest};
use crate::core::provider::{self, Effort, Secret, Span, Trouble};

/// The only place the key and the owner's words go to. No setting, message or variable of the system changes it.
const ADDRESS: &str = "https://api.anthropic.com";

/// Where Claude is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Anthropic,
    /// A made-up server on this very device, for tests. There is no way to name another one.
    Here(u16),
}
/// Tokens of one answer, what Claude thinks before it included.
const LONGEST_ANSWER: u64 = 8_000;
/// With less than this left there is no use in asking.
const LEAST_ANSWER: u64 = 1_000;
/// The most that a picture takes on Claude 4.7 and later (platform.claude.com, build-with-claude/vision, read 2026-12-28).
const PICTURE: u64 = 4_784;
/// What the server adds by itself to the instructions and to each message. A guess, and only until the next answer tells the real number.
const ADDED: u64 = 1_000;
/// For one answer from its first sign to its end. The server sends signs of life meanwhile, and those alone must not keep anybody waiting.
const WHOLE_ANSWER: Duration = Duration::from_secs(300);

type Stream = anthropic::streaming::MessageStream;

/// What `attend` tells of an answer.
enum Heard {
    Text(String),
    /// A search has brought its pages. What comes now is from them.
    Pages,
    Over(Box<Message>),
    Failed(BrainError),
}

/// An answer that is not over.
struct Answer {
    /// Whoever drops it does not want to hear more.
    heard: UnboundedReceiver<Heard>,
    /// All its text so far.
    said: String,
    /// How many messages the talk had before the question, and its size.
    before: (usize, u64),
    /// It may have so many tokens, because of this limit if that is less than usual.
    longest: (u64, Span),
}

pub struct Direct {
    client: Client,
    model: String,
    prices: Prices,
    system: TextBlockParam,
    output: OutputConfig,
    /// So many tokens an answer may have, with what is thought before it.
    longest: u64,
    purse: Purse,
    talk: Vec<MessageParam>,
    /// The instructions and the talk have at most so many tokens.
    size: u64,
    answer: Option<Answer>,
    /// Text that is not a whole line yet.
    pending: String,
    /// The same while it comes, for whoever says the opening of a long answer before its end (`core::action::opening`).
    written: watch::Sender<String>,
}

pub(super) fn photo(jpeg: String) -> ContentBlockParam {
    ImageBlockParam::from_base64(jpeg, Base64ImageSourceMediaType::Jpeg).into()
}

impl Direct {
    fn at(place: Place, key: &Secret) -> Result<Client, BrainError> {
        match place {
            Place::Anthropic => with_key(shared()?, key),
            Place::Here(port) => with_key(&line(&format!("http://127.0.0.1:{port}"), SILENCE)?, key),
        }
    }

    /// With `schema` every answer is JSON as it describes it.
    pub fn new(place: Place, model: &str, key: &Secret, effort: Effort, purse: &Purse, instructions: &str, schema: Option<&str>) -> Result<Self, BrainError> {
        Self::with(Self::at(place, key)?, model, effort, purse, instructions, schema)
    }

    /// The models that this key may use and whose price is known. Asking costs nothing, and shows whether the key is right.
    pub async fn models(place: Place, key: &Secret) -> Result<Vec<String>, BrainError> {
        let client = Self::at(place, key)?;
        let list = unheard(async { client.models().list(ModelListParams::new().limit(1_000)).await }).await.map_err(|error| match error {
            CallError::Api(error) => refused(&error),
            CallError::Timeout(_) => BrainError::Silent,
            _ => BrainError::Stopped("the list of models did not come".into()),
        })?;
        let mut names: Vec<String> = Vec::new();
        for name in list.data.iter().filter_map(|model| Prices::name(&model.id)) {
            if !names.iter().any(|known| known == name) {
                names.push(name.to_owned());
            }
        }
        Ok(names)
    }

    fn with(client: Client, model: &str, effort: Effort, purse: &Purse, instructions: &str, schema: Option<&str>) -> Result<Self, BrainError> {
        let prices = Prices::of(model).ok_or_else(|| BrainError::Refused("what this Claude costs is not known".into()))?;
        let output = OutputConfig::new().effort(match effort {
            // there is nothing below it
            Effort::None | Effort::Minimal | Effort::Low => EffortLevel::Low,
            Effort::Medium => EffortLevel::Medium,
            Effort::High => EffortLevel::High,
            Effort::Xhigh => EffortLevel::XHigh,
            Effort::Max => EffortLevel::Max,
        });
        let output = match schema {
            Some(schema) => {
                let schema = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(schema).map_err(|error| BrainError::Refused(format!("no schema: {error}")))?;
                output.format(JsonOutputFormat::new(schema))
            }
            None => output,
        };
        Ok(Self {
            client,
            model: model.to_owned(),
            prices,
            // the next request of the owner begins with the same instructions, whatever is said after them
            system: TextBlockParam::new(instructions).cache_control(CacheControl::ephemeral()),
            output,
            longest: effort.room(LONGEST_ANSWER),
            purse: purse.clone(),
            talk: Vec::new(),
            size: most(instructions) + schema.map_or(0, most),
            answer: None,
            pending: String::new(),
            written: watch::Sender::new(String::new()),
        })
    }

    /// Only sends the question off; what goes wrong after that is told by `next_line`. What was still coming of the last answer is dropped.
    pub fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.ask_with_pictures(message, picture.as_slice())
    }

    pub fn ask_with_pictures(&mut self, message: &str, pictures: &[&[u8]]) -> Result<(), BrainError> {
        let blocks = pictures.iter().map(|jpeg| ContentBlockParam::from(ImageBlockParam::from_bytes(jpeg, Base64ImageSourceMediaType::Jpeg))).collect();
        self.ask_with(message, blocks)
    }

    pub(super) fn ask_with(&mut self, message: &str, pictures: Vec<ContentBlockParam>) -> Result<(), BrainError> {
        self.catch_up();
        self.break_off();
        self.pending.clear();
        let size = self.size + ADDED + most(message) + PICTURE * pictures.len() as u64;
        let held = self.purse.hold(self.prices.question(size), self.prices.answer(size), LEAST_ANSWER, self.longest)?;
        let before = (self.talk.len(), std::mem::replace(&mut self.size, size));
        self.talk.push(MessageParam::user([ContentBlockParam::text(message)].into_iter().chain(pictures).collect::<Vec<_>>()));
        // the second mark, which the server sets at the end of the talk each time
        let params = self.params(self.talk.clone(), held.answer).cache_control(CacheControl::ephemeral());
        let longest = (held.answer, held.span);
        let (tell, heard) = unbounded_channel();
        tokio::spawn(attend(self.client.clone(), params, self.prices, held, tell));
        self.answer = Some(Answer { heard, said: String::new(), before, longest });
        Ok(())
    }

    fn params(&self, talk: Vec<MessageParam>, longest: u64) -> MessageCreateParams {
        MessageCreateParams::new(self.model.as_str(), talk, i64::try_from(longest).unwrap_or(i64::MAX))
            .system([self.system.clone()])
            .output_config(self.output.clone())
            // whatever is set for the account, since elsewhere it costs more than the table says
            .inference_geo("global")
    }

    pub fn written(&self) -> watch::Receiver<String> {
        self.written.subscribe()
    }

    pub async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        loop {
            if let Some(line) = take_line(&mut self.pending) {
                return Ok(Some(line));
            }
            let Some(answer) = &mut self.answer else { return Ok(take_rest(&mut self.pending)) };
            // whoever stops waiting here loses nothing
            let heard = answer.heard.recv().await;
            if let Err(error) = self.take(heard) {
                // half a line must not be carried out
                self.pending.clear();
                self.give_up();
                return Err(error);
            }
        }
    }

    fn take(&mut self, heard: Option<Heard>) -> Result<(), BrainError> {
        match heard {
            Some(Heard::Text(text)) => {
                self.pending += &text;
                self.written.send_replace(self.pending.clone());
                if let Some(answer) = &mut self.answer {
                    answer.said += &text;
                }
                Ok(())
            }
            // a talk has no search
            Some(Heard::Pages) => Ok(()),
            Some(Heard::Over(message)) => self.end(*message),
            Some(Heard::Failed(error)) => Err(error),
            None => Err(BrainError::Stopped("the question was dropped".into())),
        }
    }

    /// Whoever has read the line he needed does not read on, and most answers are over by the time of the next question. Then Claude gets it back
    /// whole, with its thought. Nobody waits here for what has not come yet.
    fn catch_up(&mut self) {
        while let Some(answer) = &mut self.answer
            && let Ok(heard) = answer.heard.try_recv()
        {
            if self.take(Some(heard)).is_err() {
                self.give_up();
            }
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

    /// Claude has to know what it has said, also if nobody heard it to the end. What it thought before that goes: half a thought cannot be
    /// given back, and the latest may be left out (platform.claude.com, preserved-thinking/change-tools-or-instructions, read 2026-12-28).
    fn break_off(&mut self) {
        let Some(answer) = self.answer.take() else { return };
        let said = answer.said.trim_end();
        if !said.is_empty() {
            self.size += most(said);
            self.talk.push(MessageParam::assistant(said));
        }
    }

    /// Nothing more comes. A question that got no word for an answer is forgotten, or it would be answered together with the next one.
    fn give_up(&mut self) {
        if let Some(answer) = self.answer.take_if(|answer| answer.said.trim().is_empty()) {
            self.talk.truncate(answer.before.0);
            self.size = answer.before.1;
        }
        self.break_off();
    }

    /// The answer is over. What Claude said goes back to the letter, with what it thought.
    fn end(&mut self, message: Message) -> Result<(), BrainError> {
        let Some(answer) = &mut self.answer else { return Ok(()) };
        // asked again in the same talk it would be refused again
        if matches!(message.stop_reason, Some(StopReason::Refusal | StopReason::SchemaEnforcementFailed)) {
            answer.said.clear();
        }
        finished(&message, answer.longest, self.longest)?;
        self.size = length(&message.usage);
        // the server takes no text back that is empty, and the whole talk would be refused for it from then on
        if message.content.iter().any(|block| matches!(block, ContentBlock::Text(block) if block.text.trim().is_empty())) {
            self.break_off();
        } else if !message.content.is_empty() {
            self.talk.push(message.into());
        }
        self.answer = None;
        Ok(())
    }
}

/// Whether Claude came to the end of what he had to say. He was allowed so many tokens, because of this limit if that is less than `usual`.
fn finished(message: &Message, (longest, span): (u64, Span), usual: u64) -> Result<(), BrainError> {
    match &message.stop_reason {
        Some(StopReason::EndTurn | StopReason::StopSequence) => Ok(()),
        Some(StopReason::Refusal) => Err(BrainError::Status { status: 200, body: String::new(), trouble: Trouble::Declined }),
        Some(StopReason::SchemaEnforcementFailed) => Err(BrainError::Refused("the answer did not fit its form".into())),
        Some(StopReason::MaxTokens) if longest < usual => Err(BrainError::Spent(span)),
        _ => Err(BrainError::CutOff),
    }
}

/// The library writes whole questions and answers into a detailed log, and nothing of the owner's goes into any.
fn unheard<T: Future>(work: T) -> impl Future<Output = T::Output> {
    work.with_subscriber(NoSubscriber::new())
}

/// One question from its sending to the last sign of its answer. An answer that has begun is heard to its end, whether somebody still wants it or
/// not: how much Claude thought for it is told at the end only, and it is short.
async fn attend(client: Client, params: MessageCreateParams, prices: Prices, mut held: Held, tell: UnboundedSender<Heard>) {
    // but for the few bytes in which the library asks for a stream
    let bytes_up = serde_json::to_vec(&params).map_or(0, |body| body.len());
    let start = Instant::now();
    let begun = tokio::select! {
        begun = send(&client, &params, &mut held, bytes_up) => begun,
        () = tell.closed() => {
            info!(bytes_up, waited_ms = start.elapsed().as_millis(), cost = held.counts, "nobody waits for Claude any more");
            return;
        }
    };
    let (mut stream, headers_ms) = match begun {
        Ok(begun) => begun,
        Err(error) => {
            drop(held);
            drop(tell.send(Heard::Failed(error)));
            return;
        }
    };
    held.count_all();
    let over = tokio::time::timeout(WHOLE_ANSWER, hear(&mut stream, &tell)).await.unwrap_or(Err(BrainError::Silent));
    match &over {
        Ok(message) => {
            let usage = &message.usage;
            held.counts = prices.cost(usage);
            info!(bytes_up, headers_ms, fresh = usage.input_tokens, to_cache = usage.cache_creation_input_tokens, from_cache = usage.cache_read_input_tokens, answered = usage.output_tokens, searches = searches(usage), cost = held.counts, "Claude was asked directly");
        }
        Err(error) => warn!(%error, bytes_up, headers_ms, cost = held.counts, "Claude's answer broke off"),
    }
    // whoever hears the end may ask the next question at once
    drop(held);
    drop(tell.send(over.map_or_else(Heard::Failed, |message| Heard::Over(Box::new(message)))));
    // a line that is read to its last byte can be used again
    drop(unheard(stream.try_next()).await);
}

async fn hear(stream: &mut Stream, tell: &UnboundedSender<Heard>) -> Result<Message, BrainError> {
    while let Some(event) = unheard(stream.try_next()).await.map_err(|error| broken(&error))? {
        if let Some(text) = event.text_delta() {
            drop(tell.send(Heard::Text(text.to_owned())));
        }
        if search::brings_pages(&event) {
            drop(tell.send(Heard::Pages));
        }
        if matches!(event, MessageStreamEvent::MessageStop(_)) {
            break;
        }
    }
    stream.message_so_far().cloned().ok_or_else(|| BrainError::Stopped("nothing came".into()))
}

/// Asks until there is an answer or a reason that waiting does not remove, and tells how many milliseconds its first sign took. What is held
/// for the question counts at any moment what would be lost if nobody waited any more.
async fn send(client: &Client, params: &MessageCreateParams, held: &mut Held, bytes_up: usize) -> Result<(Stream, u128), BrainError> {
    let (question, mut pauses) = (held.counts, PAUSES.iter());
    loop {
        held.counts = question;
        let start = Instant::now();
        let error = match unheard(async { client.messages().create_stream(params).accumulate().await }).await {
            Ok(stream) => return Ok((stream, start.elapsed().as_millis())),
            Err(error) => error,
        };
        let is_unsent = error.is_connect();
        // the library's own words may quote what was sent
        let (error, may_pass) = match error {
            CallError::Api(error) => {
                let error = refused(&error);
                let may_pass = error.trouble().may_pass();
                (error, may_pass)
            }
            CallError::Timeout(_) => (BrainError::Silent, is_unsent),
            CallError::Connection(_) => (BrainError::Stopped("the line broke".into()), true),
            _ => (BrainError::Stopped("the question could not be sent or its answer not be read".into()), false),
        };
        // whoever was reached and said nothing may have read all of it, and is paid for that
        if is_unsent || matches!(error, BrainError::Status { .. }) {
            held.counts = 0;
        }
        let cost = held.counts;
        let again = pauses.next().filter(|_| may_pass).map(|pause| held.count_lost().map(|()| pause));
        warn!(%error, bytes_up, waited_ms = start.elapsed().as_millis(), cost, is_asked_again = matches!(again, Some(Ok(_))), "Claude did not answer");
        let pause = match again {
            Some(Ok(pause)) => pause,
            Some(Err(empty)) => return Err(empty.into()),
            None => return Err(error),
        };
        let asked = match error.trouble() {
            Trouble::Wait { seconds: Some(seconds) } => Duration::from_secs(seconds),
            _ => *pause,
        };
        tokio::time::sleep(asked.max(*pause)).await;
    }
}

/// One for all talks, so that a new one goes on over the line that is open already. It has no key.
fn shared() -> Result<&'static Client, BrainError> {
    static SHARED: OnceLock<Client> = OnceLock::new();
    match SHARED.get() {
        Some(shared) => Ok(shared),
        None => {
            let shared = line(ADDRESS, SILENCE)?;
            Ok(SHARED.get_or_init(|| shared))
        }
    }
}

/// Opens the line to Anthropic before there is a question. The library has no call for that alone, so it asks for something and is refused, because
/// it sends no key.
pub async fn dial() -> Result<(), BrainError> {
    knock(shared()?).await
}

/// An answer that is read to its end leaves the line open, whatever it says.
async fn knock(line: &Client) -> Result<(), BrainError> {
    match unheard(async { line.models().list(ModelListParams::new().limit(1)).await }).await {
        Ok(_) | Err(CallError::Api(_)) => Ok(()),
        Err(_) => Err(BrainError::Stopped("nobody answered".into())),
    }
}

/// Goes nowhere else, whatever the server answers. Asking again is left to `send`, which waits no longer than the owner would.
fn line(address: &str, silence: Duration) -> Result<Client, BrainError> {
    let client = Client::builder().base_url(address).without_auth().no_proxy().max_redirects(0).max_retries(0).timeout(silence).read_timeout(silence).build();
    client.map_err(|_| BrainError::Stopped("no line can be opened".into()))
}

fn with_key(line: &Client, key: &Secret) -> Result<Client, BrainError> {
    // a key with something in it that cannot be sent is a wrong one
    line.to_builder().api_key(key.reveal()).build().map_err(|_| status(401, "", None))
}

/// The body is read for what it means and kept nowhere.
fn status(status: u16, body: &str, wait: Option<Duration>) -> BrainError {
    // a limit that he has set for his account himself has only this sentence (platform.claude.com, api/rate-limits, read 2026-12-28)
    let read_as = if status == 400 && body.contains("You have reached your specified") { 429 } else { status };
    BrainError::Status { status, body: String::new(), trouble: provider::refusal(read_as, body, wait.map(|wait| wait.as_secs())) }
}

fn refused(error: &ApiError) -> BrainError {
    status(error.status().as_u16(), error.raw_body(), error.retry_after())
}

fn broken(error: &StreamError) -> BrainError {
    match error {
        // such an error has no status of its own; the server writes the same body as with one
        StreamError::Event(error) => {
            let same = match error.error_type().map(|kind| kind.as_str()) {
                Some("authentication_error") => 401,
                Some("billing_error") => 402,
                Some("permission_error") => 403,
                Some("rate_limit_error") => 429,
                Some("overloaded_error") => 529,
                _ => 500,
            };
            status(same, error.raw_body(), error.retry_after())
        }
        StreamError::Timeout(_) => BrainError::Silent,
        _ => BrainError::Stopped("the answer broke off".into()),
    }
}

/// No token is shorter than a byte.
fn most(text: &str) -> u64 {
    text.len() as u64
}

#[cfg(test)]
mod tests {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use base64::Engine;
    use serde_json::{Value, json};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::task::{JoinHandle, JoinSet};
    use tracing_subscriber::fmt::MakeWriter;

    use super::super::purse::{DOLLAR, Limits};
    use super::*;
    use crate::core::provider::SONNET;

    const KEY: &str = "sk-ant-api03-invented-for-this-test";
    pub(super) const WORDS: &str = "Halamın doğum gününü takvime yaz";
    pub(super) const RULES: &str = "You drive an iPhone.";

    const PAUSE: Duration = Duration::from_millis(300);

    pub(super) enum Play {
        /// Answers with this and hangs up.
        Says(String),
        /// Begins with this, says nothing more and waits until the other side hangs up. Other questions are heard meanwhile.
        Hangs(String),
        /// The same, but goes on with the second part after a while.
        Pauses(String, String),
    }

    pub(super) struct Question {
        head: String,
        pub(super) body: String,
    }

    impl Question {
        pub(super) fn json(&self) -> Value {
            serde_json::from_str(&self.body).expect("a question is json")
        }

        /// What stands behind this name, to the byte. The names asked for here stand in no text of a test.
        fn raw(&self, name: &str) -> &str {
            let start = self.body.find(&format!("\"{name}\":[")).expect("it is there") + name.len() + 3;
            let (mut depth, mut is_text, mut is_escaped) = (0, false, false);
            for (at, byte) in self.body.bytes().enumerate().skip(start) {
                match byte {
                    _ if is_escaped => is_escaped = false,
                    b'\\' => is_escaped = true,
                    b'"' => is_text = !is_text,
                    b'[' | b'{' if !is_text => depth += 1,
                    b']' | b'}' if !is_text => {
                        depth -= 1;
                        if depth == 0 {
                            return &self.body[start..at];
                        }
                    }
                    _ => {}
                }
            }
            panic!("it has no end")
        }
    }

    async fn question(caller: &mut TcpStream) -> Question {
        let (mut request, mut part) = (Vec::new(), [0; 4096]);
        loop {
            let count = caller.read(&mut part).await.expect("a request");
            assert!(count > 0, "the caller hung up in the middle of a question");
            request.extend_from_slice(&part[..count]);
            let Some(end) = request.windows(4).position(|bytes| bytes == b"\r\n\r\n") else { continue };
            let head = String::from_utf8_lossy(&request[..end]).to_lowercase();
            let length = head.lines().find_map(|line| line.strip_prefix("content-length:")?.trim().parse::<usize>().ok()).unwrap_or(0);
            if request.len() >= end + 4 + length {
                return Question { head, body: String::from_utf8(request.split_off(end + 4)).expect("text") };
            }
        }
    }

    /// Plays one part for each question and hands over what was asked. Whoever asks more often than that is refused by the system.
    pub(super) async fn server(plays: Vec<Play>) -> (Client, JoinHandle<Vec<Question>>) {
        server_with(plays, SILENCE).await
    }

    async fn server_with(plays: Vec<Play>, silence: Duration) -> (Client, JoinHandle<Vec<Question>>) {
        let door = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let line = line(&format!("http://{}", door.local_addr().expect("an address")), silence).expect("a line");
        let asked = tokio::spawn(async move {
            let (mut asked, mut open) = (Vec::new(), JoinSet::new());
            for play in plays {
                let (mut caller, _) = door.accept().await.expect("a caller");
                asked.push(question(&mut caller).await);
                match play {
                    Play::Says(answer) => caller.write_all(answer.as_bytes()).await.expect("answered"),
                    Play::Hangs(beginning) => {
                        caller.write_all(beginning.as_bytes()).await.expect("begun");
                        open.spawn(async move { while caller.read(&mut [0; 64]).await.is_ok_and(|count| count > 0) {} });
                    }
                    Play::Pauses(beginning, rest) => {
                        caller.write_all(beginning.as_bytes()).await.expect("begun");
                        open.spawn(async move {
                            tokio::time::sleep(PAUSE).await;
                            caller.write_all(rest.as_bytes()).await.expect("somebody still listens");
                        });
                    }
                }
            }
            open.join_all().await;
            asked
        });
        (with_key(&line, &Secret::new(KEY)).expect("a client"), asked)
    }

    fn reply(status: &str, more: &str, body: &str) -> Play {
        Play::Says(format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\n{more}content-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()))
    }

    fn error(kind: &str, message: &str) -> Value {
        json!({ "type": "error", "error": { "type": kind, "message": message }, "request_id": "req_1" })
    }

    pub(super) fn stream(events: &[Value]) -> String {
        let events: String = events.iter().map(|event| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().unwrap_or_default())).collect();
        format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n{events}")
    }

    /// What was read fresh, written to the cache and read from it.
    const READ: [u64; 3] = [3, 400, 2000];
    /// What Sonnet costs for that with the answer of `says`, in billionths of a dollar.
    const ONE: u64 = 3 * 2_000 + 400 * 2_500 + 2_000 * 100 + 9 * 10_000;
    /// The longest answer of Sonnet.
    const LONGEST: u64 = LONGEST_ANSWER * 10_000;

    /// The most that a first question with these words can cost Sonnet.
    fn price_of(words: &str) -> u64 {
        (ADDED + most(RULES) + most(words)) * 2_500
    }

    fn beginning(thought: &str, texts: &[&str]) -> Vec<Value> {
        beginning_with(READ, thought, texts)
    }

    /// A thought, as the server gives it: sealed and without its words, and with something in it that nobody here knows. Then these texts.
    fn beginning_with(read: [u64; 3], thought: &str, texts: &[&str]) -> Vec<Value> {
        let usage = json!({ "input_tokens": read[0], "cache_creation_input_tokens": read[1], "cache_read_input_tokens": read[2], "output_tokens": 1 });
        let mut events = vec![
            json!({ "type": "message_start", "message": { "id": "msg_1", "type": "message", "role": "assistant", "model": SONNET, "content": [], "stop_reason": null, "stop_sequence": null, "usage": usage } }),
            json!({ "type": "content_block_start", "index": 0, "content_block": { "type": "thinking", "thinking": "", "signature": "", "later": "kept" } }),
            json!({ "type": "ping" }),
            json!({ "type": "content_block_delta", "index": 0, "delta": { "type": "signature_delta", "signature": thought } }),
            json!({ "type": "content_block_stop", "index": 0 }),
            json!({ "type": "content_block_start", "index": 1, "content_block": { "type": "text", "text": "" } }),
        ];
        events.extend(texts.iter().map(|text| json!({ "type": "content_block_delta", "index": 1, "delta": { "type": "text_delta", "text": text } })));
        events
    }

    fn ended(thought: &str, texts: &[&str], stop: &str, output: u64) -> Play {
        ended_with(READ, thought, texts, stop, output)
    }

    fn ended_with(read: [u64; 3], thought: &str, texts: &[&str], stop: &str, output: u64) -> Play {
        let mut events = beginning_with(read, thought, texts);
        events.extend([
            json!({ "type": "content_block_stop", "index": 1 }),
            json!({ "type": "message_delta", "delta": { "stop_reason": stop, "stop_sequence": null }, "usage": { "output_tokens": output } }),
            json!({ "type": "message_stop" }),
        ]);
        Play::Says(stream(&events))
    }

    fn says(text: &str) -> Play {
        ended("a-thought", &[text], "end_turn", 9)
    }

    fn plenty() -> Purse {
        Purse::new(Limits { request: 100 * DOLLAR, day: 1_000 * DOLLAR }, 0)
    }

    pub(super) fn talk(client: Client, purse: &Purse) -> Direct {
        Direct::with(client, SONNET, Effort::Low, purse, RULES, None).expect("a talk")
    }

    /// What a line of the log says about this.
    pub(super) fn number(line: &str, name: &str) -> u128 {
        let told = line.split(&format!(" {name}=")).nth(1).and_then(|rest| rest.split_whitespace().next()?.parse().ok());
        told.unwrap_or_else(|| panic!("no {name}: {line}"))
    }

    /// How much of a question the log tells.
    fn sent(question: &Question) -> u128 {
        (question.body.len() - ",\"stream\":true".len()) as u128
    }

    async fn lines(claude: &mut Direct) -> Vec<String> {
        let mut lines = Vec::new();
        while let Some(line) = claude.next_line().await.expect("a line") {
            lines.push(line);
        }
        lines
    }

    /// What was said before is in the later question to the byte, and there is more behind it.
    fn assert_grown(earlier: &Question, later: &Question) {
        assert_eq!(earlier.raw("system"), later.raw("system"));
        let (before, after) = (earlier.raw("messages"), later.raw("messages"));
        assert!(after.len() > before.len() && after.starts_with(before), "{before}\n{after}");
    }

    #[tokio::test]
    async fn a_question_goes_over_the_line_that_was_opened_before_it() {
        let door = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let line = line(&format!("http://{}", door.local_addr().expect("an address")), SILENCE).expect("a line");
        let asked = tokio::spawn(async move {
            // only one caller is let in
            let (mut caller, _) = door.accept().await.expect("a caller");
            let first = question(&mut caller).await;
            let refusal = error("authentication_error", "x-api-key header is required").to_string();
            let refusal = format!("HTTP/1.1 401 Unauthorized\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{refusal}", refusal.len());
            caller.write_all(refusal.as_bytes()).await.expect("answered");
            let second = tokio::time::timeout(Duration::from_secs(5), question(&mut caller)).await.expect("on the same line");
            let Play::Says(answer) = says("look") else { panic!("it says something") };
            caller.write_all(answer.as_bytes()).await.expect("answered");
            (first, second)
        });
        knock(&line).await.expect("the line is open");
        let mut claude = talk(with_key(&line, &Secret::new(KEY)).expect("a client"), &plenty());
        claude.ask("Sayfa", None).expect("asked");
        assert_eq!(lines(&mut claude).await, ["look"]);
        let (first, second) = asked.await.expect("asked twice");
        assert!(!first.head.contains("authorization") && !first.head.contains(KEY) && first.body.is_empty(), "{}", first.head);
        assert!(second.head.contains(KEY) && second.body.contains("Sayfa"));
    }

    #[tokio::test]
    async fn each_attached_picture_counts() {
        let (client, asked) = server(vec![says("OK")]).await;
        let purse = plenty();
        let mut claude = talk(client, &purse);
        claude.ask_with("read", vec![photo("/9gB".into()), photo("/9gC".into())]).expect("asked");
        assert_eq!(purse.used(), price_of("read") + 2 * PICTURE * 2_500 + LONGEST);
        assert_eq!(lines(&mut claude).await, ["OK"]);
        let content = &asked.await.expect("asked")[0].json()["messages"][0]["content"];
        assert!(content[1]["source"]["data"] == "/9gB" && content[2]["source"]["data"] == "/9gC");
    }

    #[tokio::test]
    async fn ten_questions_in_a_row_begin_with_the_same_bytes() {
        let texts: Vec<String> = (0..10).map(|number| format!("open \"Uygulama {number}\"\nlook")).collect();
        let plays = texts.iter().enumerate().map(|(number, text)| ended(&format!("thought-{number}"), &[&text[..9], &text[9..]], "end_turn", 9)).collect();
        let (client, asked) = server(plays).await;
        let mut claude = talk(client, &plenty());
        for (number, text) in texts.iter().enumerate() {
            let picture = [2, 5].contains(&number).then_some([0xFF, 0xD8, number as u8]);
            claude.ask(&format!("Sayfa {number}: \"ş\" \\ []{{}}"), picture.as_ref().map(<[u8; 3]>::as_slice)).expect("asked");
            assert_eq!(lines(&mut claude).await.join("\n"), *text);
        }
        let asked = asked.await.expect("asked");
        asked.windows(2).for_each(|pair| assert_grown(&pair[0], &pair[1]));
        let mark = json!({ "type": "ephemeral" });
        for (number, question) in asked.iter().enumerate() {
            let body = question.json();
            assert_eq!((&body["model"], &body["stream"], &body["max_tokens"], &body["output_config"]), (&json!(SONNET), &json!(true), &json!(LONGEST_ANSWER), &json!({ "effort": "low" })));
            // one mark behind the instructions, one that the server sets at the end of the talk, and none that would have to move
            assert_eq!((&body["system"][0]["text"], &body["system"][0]["cache_control"], &body["cache_control"]), (&json!(RULES), &mark, &mark));
            assert!(!question.raw("messages").contains("cache_control"));
            assert_eq!(body["inference_geo"], "global", "the prices are those for that");
            assert_eq!(body["messages"].as_array().map(Vec::len), Some(2 * number + 1));
        }
        let last = asked[9].json();
        assert_eq!(last["messages"][1]["content"], json!([{ "type": "thinking", "thinking": "", "signature": "thought-0", "later": "kept" }, { "type": "text", "text": texts[0] }]));
        let picture = base64::engine::general_purpose::STANDARD.encode([0xFF, 0xD8, 5]);
        assert_eq!((&last["messages"][10]["content"][1]["type"], &last["messages"][10]["content"][1]["source"]["data"]), (&json!("image"), &json!(picture)));
        assert!(asked[0].head.contains("anthropic-version: 2026-10-21"), "{}", asked[0].head);
    }

    #[tokio::test]
    async fn after_an_answer_that_was_broken_off_the_talk_only_grows() {
        let half = stream(&beginning("half-a-thought", &["open \"Notlar\"\nta", "p \"Yeni"]));
        let (client, asked) = server_with(vec![says("look"), Play::Hangs(half), says("tap \"Bitti\""), says("done")], Duration::from_secs(2)).await;
        let mut claude = talk(client, &plenty());
        claude.ask("bir", None).expect("asked");
        assert_eq!(lines(&mut claude).await, ["look"]);
        claude.ask("iki", None).expect("asked");
        assert_eq!(claude.next_line().await.expect("a line").as_deref(), Some("open \"Notlar\""));
        // more of it may have come by now or not
        while !claude.answer.as_ref().is_some_and(|answer| answer.said.ends_with("Yeni")) {
            assert!(tokio::time::timeout(Duration::from_millis(50), claude.next_line()).await.is_err(), "half a line is no line");
        }
        claude.ask("üç", None).expect("asked");
        assert_eq!(lines(&mut claude).await, ["tap \"Bitti\""], "nothing of the old answer");
        claude.ask("dört", None).expect("asked");
        assert_eq!(lines(&mut claude).await, ["done"]);
        let asked = asked.await.expect("asked");
        asked.windows(2).for_each(|pair| assert_grown(&pair[0], &pair[1]));
        let last = asked[3].json();
        let kinds = |message: usize| last["messages"][message]["content"].as_array().map(|parts| parts.iter().filter_map(|part| part["type"].as_str()).collect::<Vec<_>>()).unwrap_or_default();
        assert_eq!((last["messages"][3]["role"].as_str(), last["messages"][3]["content"].to_string().contains("open \\\"Notlar\\\"\\ntap \\\"Yeni")), (Some("assistant"), true));
        assert!(!asked[3].body.contains("half-a-thought") && kinds(1) == ["thinking", "text"] && kinds(5) == ["thinking", "text"], "{last}");
    }

    #[tokio::test]
    async fn an_answer_that_is_over_goes_back_whole_although_nobody_read_its_end() {
        let (client, asked) = server(vec![ended("a-thought", &["open \"Notlar\"\nlo", "ok\n"], "end_turn", 9), says("done")]).await;
        let purse = plenty();
        let mut claude = talk(client, &purse);
        claude.ask("bir", None).expect("asked");
        assert_eq!(claude.next_line().await.expect("a line").as_deref(), Some("open \"Notlar\""));
        // the phone does what the line says
        tokio::time::sleep(Duration::from_millis(200)).await;
        claude.ask("iki", None).expect("asked");
        assert_eq!(lines(&mut claude).await, ["done"], "nothing of the old answer");
        assert_eq!(purse.used(), 2 * ONE);
        let content = &asked.await.expect("asked")[1].json()["messages"][1]["content"];
        assert_eq!((&content[0]["signature"], &content[1]["text"]), (&json!("a-thought"), &json!("open \"Notlar\"\nlook\n")));
    }

    #[tokio::test]
    async fn a_question_that_overtakes_another_leaves_it_in_the_talk() {
        let (client, asked) = server(vec![Play::Hangs(String::new()), says("done")]).await;
        let purse = plenty();
        let mut claude = talk(client, &purse);
        claude.ask("bir", None).expect("asked");
        // it goes out although nobody waits for it
        tokio::time::sleep(Duration::from_millis(200)).await;
        claude.ask("iki", None).expect("asked");
        assert_eq!(lines(&mut claude).await, ["done"]);
        assert_eq!(purse.used(), price_of("bir") + ONE, "the first may have been read and paid for");
        let asked = asked.await.expect("the first one was hung up on");
        assert_grown(&asked[0], &asked[1]);
        assert_eq!(asked[1].json()["messages"].as_array().map(Vec::len), Some(2));
    }

    #[tokio::test]
    async fn every_trouble_is_the_one_that_is_known_already() {
        let wait = |seconds| Trouble::Wait { seconds: Some(seconds) };
        let limit = |day: &str| Trouble::Limit { until: day.parse().ok() };
        let spend = json!({ "type": "error", "error": { "type": "rate_limit_error", "message": "You have reached your API usage limits", "details": { "error_code": "enforced_spend_limit_reached" } } });
        let own = "You have reached your specified API usage limits. You will regain access on 2027-02-01 at 00:00 UTC.";
        let busy = || reply("529 Overloaded", "", &error("overloaded_error", "Overloaded").to_string());
        let midway = |kind: &str| Play::Says(stream(&[beginning("a", &["ta"]), vec![error(kind, "private")]].concat()));
        let cases = [
            (vec![reply("401 Unauthorized", "", &error("authentication_error", &format!("{KEY} is wrong, {WORDS}")).to_string())], Trouble::Status(401)),
            (vec![reply("402 Payment Required", "", &error("billing_error", "private").to_string())], Trouble::NoCredit),
            (vec![reply("400 Bad Request", "", &error("invalid_request_error", "Your credit balance is too low to access the Anthropic API. Please go to Plans & Billing to upgrade or purchase credits.").to_string())], Trouble::NoCredit),
            (vec![reply("404 Not Found", "", &error("not_found_error", "private").to_string())], Trouble::Status(404)),
            (vec![reply("429 Too Many Requests", "", &spend.to_string())], Trouble::Limit { until: None }),
            (vec![reply("400 Bad Request", "", &error("invalid_request_error", own).to_string())], limit("2027-02-01")),
            // nobody holds his phone for a minute
            (vec![reply("429 Too Many Requests", "retry-after: 60\r\n", &error("rate_limit_error", "private").to_string())], wait(60)),
            (vec![busy(), busy(), busy()], Trouble::Status(529)),
            (vec![ended("a", &["ta"], "refusal", 2)], Trouble::Declined),
            (vec![midway("overloaded_error")], Trouble::Status(529)),
            (vec![midway("billing_error")], Trouble::NoCredit),
            (vec![Play::Says(stream(&beginning("a", &["ta"])))], Trouble::Unreachable),
            (vec![ended("a", &["ta"], "max_tokens", 2)], Trouble::Unreachable),
            (vec![ended("a", &["ta"], "something_new", 2)], Trouble::Unreachable),
        ];
        for (plays, expected) in cases {
            let count = plays.len();
            let (client, asked) = server(plays).await;
            let mut claude = talk(client, &plenty());
            claude.ask(WORDS, None).expect("asked");
            let error = claude.next_line().await.expect_err("no half line is told");
            assert_eq!(error.trouble(), expected);
            for told in [error.to_string(), format!("{error:?}")] {
                assert!(!told.contains(KEY) && !told.contains("Hala") && !told.contains("private") && !told.contains("You have"), "{told}");
            }
            assert!(matches!(claude.next_line().await, Ok(None)), "it is told once");
            assert_eq!(asked.await.expect("asked").len(), count);
        }
    }

    #[tokio::test]
    async fn a_busy_server_is_asked_again_and_a_question_that_failed_is_forgotten() {
        let busy = || reply("529 Overloaded", "", &error("overloaded_error", "Overloaded").to_string());
        let wrong = reply("400 Bad Request", "", &error("invalid_request_error", "no").to_string());
        let (client, asked) = server(vec![busy(), says("look"), ended("a", &["ta"], "refusal", 2), wrong, says("done")]).await;
        let mut claude = talk(client, &plenty());
        claude.ask("bir", None).expect("asked");
        assert_eq!(lines(&mut claude).await, ["look"], "the second time");
        for refused in ["iki", "üç"] {
            claude.ask(refused, None).expect("asked");
            claude.next_line().await.expect_err("refused");
        }
        claude.ask("dört", None).expect("asked");
        assert_eq!(lines(&mut claude).await, ["done"]);
        let asked = asked.await.expect("asked");
        assert_eq!(asked[0].body, asked[1].body);
        assert_grown(&asked[1], &asked[4]);
        let last = asked[4].json();
        assert_eq!((last["messages"].as_array().map(Vec::len), &last["messages"][2]["content"][0]["text"]), (Some(3), &json!("dört")));
    }

    #[tokio::test]
    async fn the_line_goes_nowhere_but_to_its_address() {
        assert_eq!(Direct::at(Place::Anthropic, &Secret::new(KEY)).expect("a client").base_url(), "https://api.anthropic.com");
        let elsewhere = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let moved = format!("location: http://{}/v1/messages\r\n", elsewhere.local_addr().expect("an address"));
        let (client, asked) = server(vec![reply("307 Temporary Redirect", &moved, "")]).await;
        let mut claude = talk(client, &plenty());
        claude.ask(WORDS, None).expect("asked");
        assert_eq!(claude.next_line().await.expect_err("not followed").trouble(), Trouble::Status(307));
        assert_eq!(asked.await.expect("asked").len(), 1);
        assert!(tokio::time::timeout(Duration::from_millis(200), elsewhere.accept()).await.is_err(), "nobody came");
    }

    #[tokio::test]
    async fn a_server_that_says_nothing_is_given_up_on() {
        const PATIENCE: Duration = Duration::from_millis(400);
        for beginning in [String::new(), stream(&beginning("a", &["open \"Notlar\"\nta"]))] {
            let is_begun = !beginning.is_empty();
            let (client, asked) = server_with(vec![Play::Hangs(beginning)], PATIENCE).await;
            let purse = plenty();
            let mut claude = talk(client, &purse);
            claude.ask(WORDS, None).expect("asked");
            if is_begun {
                assert_eq!(claude.next_line().await.expect("a line").as_deref(), Some("open \"Notlar\""));
            }
            let told = tokio::time::timeout(10 * PATIENCE, claude.next_line()).await.expect("in time");
            assert!(matches!(told, Err(BrainError::Silent)), "{told:?}");
            // how much was thought nobody told, so it counts as the most that was allowed
            assert_eq!(purse.used(), price_of(WORDS) + if is_begun { LONGEST } else { 0 });
            assert_eq!(asked.await.expect("it is hung up on").len(), 1, "it is not asked twice for that");
        }
    }

    #[tokio::test]
    async fn at_the_limit_nothing_more_is_asked() {
        // enough for one question with a short answer and not for the one after it
        let nearly = price_of("bir") + 1_200 * 10_000;
        for (limits, before, span) in [(Limits { request: nearly, day: DOLLAR }, 0, Span::Request), (Limits { request: DOLLAR, day: DOLLAR + nearly }, DOLLAR, Span::Day)] {
            let purse = Purse::new(limits, before);
            let (client, asked) = server(vec![says("look")]).await;
            let mut claude = talk(client, &purse);
            claude.ask("bir", None).expect("asked");
            assert_eq!(lines(&mut claude).await, ["look"]);
            assert_eq!(purse.used(), ONE);
            let error = claude.ask("iki", None).expect_err("too much");
            assert!(matches!(&error, BrainError::Spent(told) if *told == span) && error.trouble() == Trouble::Spent(span), "{error}");
            assert_eq!((purse.used(), claude.next_line().await.expect("nothing comes")), (ONE, None));
            let asked = asked.await.expect("asked");
            assert_eq!((asked.len(), &asked[0].json()["max_tokens"]), (1, &json!(1_200)), "an answer is no longer than what is left");
        }
    }

    #[tokio::test]
    async fn a_talk_of_ten_questions_costs_what_the_page_says() {
        // the first question goes into the cache, and each later one reads what was there and adds a hundred
        let read = |number: u64| if number == 0 { [3, 900, 0] } else { [3, 100, 800 + 100 * number] };
        let (client, _) = server((0..10).map(|number| ended_with(read(number), "a-thought", &["look"], "end_turn", 20)).collect()).await;
        let purse = plenty();
        let mut claude = talk(client, &purse);
        for number in 0..10 {
            let before = purse.used();
            claude.ask(&format!("Sayfa {number}"), None).expect("asked");
            // how long the talk is by now the server has told, the thoughts in it included
            let talk = if number == 0 { most(RULES) } else { read(number - 1).iter().sum::<u64>() + 20 };
            assert_eq!(purse.used() - before, (talk + ADDED + most("Sayfa 0")) * 2_500 + LONGEST, "all of it into the cache, and the longest answer: {number}");
            assert_eq!(lines(&mut claude).await, ["look"]);
        }
        // $2.00, $2.50, $0.10 and $10.00 for a million: 30 fresh ones $0.00006, 1,800 into the cache $0.0045, 11,700 from it $0.00117, 200 answered $0.002
        assert_eq!(purse.used(), 7_730_000, "$0.00773");
    }

    #[tokio::test]
    async fn a_claude_without_a_price_is_not_asked() {
        let (client, asked) = server(Vec::new()).await;
        let error = Direct::with(client, "claude-sonnet-9", Effort::Low, &plenty(), RULES, None).err().expect("nobody knows what it costs");
        assert!(matches!(error, BrainError::Refused(_)), "{error}");
        assert!(asked.await.expect("nobody came").is_empty());
    }

    #[tokio::test]
    async fn the_log_tells_a_slow_line_from_a_slow_model() {
        let paper = Paper::default();
        let _guard = tracing::subscriber::set_default(paper.clone().log());
        // the headers come at once, and the answer after a while
        let Play::Says(whole) = says("look") else { panic!("it is said") };
        let (headers, rest) = whole.split_at(whole.find("event: ").expect("the first event"));
        let (client, asked) = server(vec![Play::Pauses(headers.into(), rest.into())]).await;
        let (mut claude, start) = (talk(client, &plenty()), Instant::now());
        claude.ask(WORDS, Some(&[7; 5_000])).expect("asked");
        assert_eq!(lines(&mut claude).await, ["look"]);
        let whole = start.elapsed().as_millis();
        let told = paper.line("asked directly").await;
        assert!(number(&told, "headers_ms") + PAUSE.as_millis() / 2 < whole, "{whole}: {told}");
        assert_eq!((number(&told, "cost"), number(&told, "bytes_up")), (ONE.into(), sent(&asked.await.expect("asked")[0])));

        let (client, asked) = server_with(vec![Play::Hangs(String::new())], PAUSE).await;
        let mut claude = talk(client, &plenty());
        claude.ask(WORDS, None).expect("asked");
        claude.next_line().await.expect_err("silent");
        let told = paper.line("did not answer").await;
        assert!(number(&told, "waited_ms") >= PAUSE.as_millis() && told.contains("is_asked_again=false"), "{told}");
        assert_eq!((number(&told, "cost"), number(&told, "bytes_up")), (price_of(WORDS).into(), sent(&asked.await.expect("asked")[0])));
    }

    #[tokio::test]
    async fn every_try_that_is_lost_counts() {
        // it is reached and hangs up without a word
        let lost = || Play::Says(String::new());
        let (client, _) = server(vec![lost(), says("look")]).await;
        let purse = plenty();
        let mut claude = talk(client, &purse);
        claude.ask(WORDS, None).expect("asked");
        assert_eq!(lines(&mut claude).await, ["look"]);
        assert_eq!(purse.used(), price_of(WORDS) + ONE);

        let (client, asked) = server(vec![lost(), lost(), lost()]).await;
        let purse = plenty();
        let mut claude = talk(client, &purse);
        claude.ask(WORDS, None).expect("asked");
        assert_eq!(claude.next_line().await.expect_err("nothing").trouble(), Trouble::Unreachable);
        assert_eq!((purse.used(), asked.await.expect("asked").len()), (3 * price_of(WORDS), 3));

        // here there is not enough for a second try
        let paper = Paper::default();
        let _guard = tracing::subscriber::set_default(paper.clone().log());
        let (client, asked) = server(vec![lost()]).await;
        let purse = Purse::new(Limits { request: price_of(WORDS) + LEAST_ANSWER * 10_000, day: DOLLAR }, 0);
        let mut claude = talk(client, &purse);
        claude.ask(WORDS, None).expect("asked");
        assert!(matches!(claude.next_line().await, Err(BrainError::Spent(Span::Request))));
        assert_eq!((purse.used(), asked.await.expect("asked").len()), (price_of(WORDS), 1));
        assert!(paper.line("did not answer").await.contains("is_asked_again=false"));
    }

    #[tokio::test]
    async fn whoever_goes_while_a_busy_server_is_given_time_pays_nothing() {
        let paper = Paper::default();
        let _guard = tracing::subscriber::set_default(paper.clone().log());
        let busy = reply("429 Too Many Requests", "retry-after: 5\r\n", &error("rate_limit_error", "private").to_string());
        let (client, _) = server(vec![busy]).await;
        let purse = plenty();
        let mut claude = talk(client, &purse);
        claude.ask(WORDS, None).expect("asked");
        assert!(paper.line("did not answer").await.contains("is_asked_again=true"));
        drop(claude);
        assert_eq!(number(&paper.line("nobody waits").await, "cost"), 0);
        assert_eq!(purse.used(), 0);
    }

    #[tokio::test]
    async fn an_answer_that_the_limit_cuts_off_says_so_and_ends_before_the_half_line() {
        let (client, asked) = server(vec![ended("a", &["open \"Notlar\"\ntap \"Hepsini"], "max_tokens", 2_000)]).await;
        let mut claude = talk(client, &Purse::new(Limits { request: price_of("bir") + 2_000 * 10_000, day: DOLLAR }, 0));
        claude.ask("bir", None).expect("asked");
        assert_eq!(claude.next_line().await.expect("a line").as_deref(), Some("open \"Notlar\""));
        assert!(matches!(claude.next_line().await, Err(BrainError::Spent(Span::Request))));
        assert_eq!(asked.await.expect("asked").len(), 1);
    }

    #[tokio::test]
    async fn what_was_not_answered_costs_only_what_may_have_been_read() {
        // nobody listens there
        let door = TcpListener::bind("127.0.0.1:0").await.expect("a port");
        let nobody = with_key(&line(&format!("http://{}", door.local_addr().expect("an address")), SILENCE).expect("a line"), &Secret::new(KEY)).expect("a client");
        drop(door);
        let purse = plenty();
        let mut claude = talk(nobody, &purse);
        claude.ask(WORDS, None).expect("asked");
        assert!(matches!(claude.next_line().await, Err(BrainError::Stopped(_))));
        assert_eq!(purse.used(), 0);

        let (client, _) = server(vec![reply("401 Unauthorized", "", "{}")]).await;
        let mut claude = talk(client, &purse);
        claude.ask(WORDS, None).expect("asked");
        claude.next_line().await.expect_err("refused");
        assert_eq!(purse.used(), 0);

        // an answer that nobody wants any more is heard to its end, and only then it is known what it cost
        let Play::Says(whole) = ended("a", &["look\n", "tap \"Not\""], "end_turn", 700) else { panic!("it is said") };
        let second = whole[..whole.find("tap ").expect("the second text")].rfind("event: ").expect("its event");
        let (beginning, rest) = whole.split_at(second);
        let (client, asked) = server(vec![Play::Pauses(beginning.into(), rest.into())]).await;
        let mut claude = talk(client, &purse);
        claude.ask(WORDS, None).expect("asked");
        assert_eq!(claude.next_line().await.expect("a line").as_deref(), Some("look"));
        drop(claude);
        assert_eq!(purse.used(), price_of(WORDS) + LONGEST, "as much as it may become");
        asked.await.expect("asked");
        tokio::time::sleep(PAUSE).await;
        assert_eq!(purse.used(), ONE - 9 * 10_000 + 700 * 10_000);
    }

    #[tokio::test]
    async fn an_answer_without_a_word_is_not_given_back() {
        let (client, asked) = server(vec![ended("a", &[""], "end_turn", 2), says("done")]).await;
        let mut claude = talk(client, &plenty());
        claude.ask("bir", None).expect("asked");
        assert_eq!(claude.next_line().await.expect("nothing"), None);
        claude.ask("iki", None).expect("asked");
        assert_eq!(lines(&mut claude).await, ["done"]);
        let last = asked.await.expect("asked")[1].json();
        assert!(last["messages"].as_array().is_some_and(|talk| talk.len() == 2 && talk.iter().all(|message| message["role"] == "user")), "{last}");
    }

    #[tokio::test]
    async fn a_form_is_asked_for_and_one_that_does_not_fit_is_no_answer() {
        const FORM: &str = r#"{"type":"object","additionalProperties":false,"required":["over"],"properties":{"over":{"type":"integer"}}}"#;
        let (client, asked) = server(vec![says("{\"over\":\n 1}"), ended("a", &["{\"ov"], "schema_enforcement_failed", 2)]).await;
        for is_right in [true, false] {
            let mut claude = Direct::with(client.clone(), SONNET, Effort::Low, &plenty(), RULES, Some(FORM)).expect("a talk");
            claude.ask("ne bitti?", None).expect("asked");
            let form = claude.whole().await;
            assert!(if is_right { matches!(form.as_deref(), Ok("{\"over\":\n1}")) } else { matches!(form, Err(BrainError::Refused(_))) }, "{form:?}");
        }
        let output = &asked.await.expect("asked")[0].json()["output_config"];
        assert_eq!(output, &json!({ "effort": "low", "format": { "type": "json_schema", "schema": serde_json::from_str::<Value>(FORM).expect("json") } }));
    }

    /// Keeps every line of the most detailed log there is.
    #[derive(Clone, Default)]
    pub(super) struct Paper(Arc<Mutex<Vec<u8>>>);

    impl Paper {
        pub(super) fn log(self) -> impl tracing::Subscriber + Send + Sync {
            tracing_subscriber::fmt().with_max_level(tracing::Level::TRACE).with_writer(self).with_ansi(false).finish()
        }

        /// The first line with these words, as soon as it is written.
        pub(super) async fn line(&self, words: &str) -> String {
            let written = async {
                loop {
                    if let Some(line) = self.text().lines().find(|line| line.contains(words)) {
                        return line.to_owned();
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
            };
            tokio::time::timeout(Duration::from_secs(4), written).await.expect("it is written")
        }

        fn text(&self) -> String {
            String::from_utf8(self.0.lock().expect("paper").clone()).expect("text")
        }
    }

    impl Write for Paper {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().expect("paper").extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for Paper {
        type Writer = Self;

        fn make_writer(&'a self) -> Self {
            self.clone()
        }
    }

    #[tokio::test]
    async fn nothing_that_was_said_is_in_any_log() {
        let paper = Paper::default();
        // the runtime of a test has one thread, so this holds for what it spawns, too
        let _guard = tracing::subscriber::set_default(paper.clone().log());
        let busy = reply("529 Overloaded", "", &error("overloaded_error", WORDS).to_string());
        let (client, _) = server(vec![busy, says("say \"Halana yazdım\""), reply("401 Unauthorized", "", &error("authentication_error", KEY).to_string())]).await;
        let mut claude = talk(client, &plenty());
        claude.ask(WORDS, Some(b"a picture")).expect("asked");
        assert_eq!(lines(&mut claude).await, ["say \"Halana yazdım\""]);
        claude.ask(WORDS, None).expect("asked");
        claude.next_line().await.expect_err("refused");
        let log = paper.text();
        assert!(log.contains("is_asked_again=true") && log.contains("from_cache=2000"), "it does listen: {log}");
        assert!(!log.contains("Hala") && !log.contains(KEY) && !log.contains(RULES) && !log.contains("a-thought"), "{log}");
    }
}
