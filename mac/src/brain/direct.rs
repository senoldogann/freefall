//! Claude, asked over HTTP with a key, for a phone that has no Claude Code (research_notes/2026-12-28-claude-directly.md). Anthropic's own
//! library speaks to the server. What it is told here only ever grows at its end: Sonnet 5.6 refuses a talk whose earlier part has changed,
//! and what was said before is read from the cache at a twentieth of the price.

use std::sync::OnceLock;
use std::time::Duration;

use anthropic::types::messages::{
    Base64ImageSourceMediaType, CacheControl, ContentBlock, ContentBlockParam, EffortLevel, ImageBlockParam, JsonOutputFormat, Message, MessageCreateParams, MessageParam, MessageStreamEvent, OutputConfig, StopReason, TextBlockParam, Usage,
};
use anthropic::{ApiError, CallError, Client, StreamError};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tracing::instrument::WithSubscriber;
use tracing::subscriber::NoSubscriber;
use tracing::{info, warn};

use super::chat::PAUSES;
use super::purse::{Held, Purse};
use super::{BrainError, SILENCE, take_line, take_rest};
use crate::core::provider::{self, Secret, Span, Trouble};

/// The only place the key and the owner's words go to. No setting, message or variable of the system changes it.
const ADDRESS: &str = "https://api.anthropic.com";
/// Of one answer, what Claude thinks before it included.
const LONGEST_ANSWER: u64 = 16_000;
/// With less than this left there is no use in asking.
const LEAST_ANSWER: u64 = 1_000;
/// The most that a picture takes on Claude 4.7 and later (platform.claude.com, build-with-claude/vision, read 2026-12-28).
const PICTURE: u64 = 4_784;
/// What the server adds to a talk by itself. A guess, and only until the first answer tells the real number.
const ADDED: u64 = 1_000;
/// For one answer from its first sign to its end. The server sends signs of life meanwhile, and those alone must not keep anybody waiting.
const WHOLE_ANSWER: Duration = Duration::from_secs(300);

type Stream = anthropic::streaming::MessageStream;

/// Why there is no answer, and how many tokens it may have cost all the same.
struct Lost {
    error: BrainError,
    counts: u64,
}

/// What `attend` tells of an answer.
enum Heard {
    Text(String),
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
    system: TextBlockParam,
    output: OutputConfig,
    purse: Purse,
    talk: Vec<MessageParam>,
    /// The instructions and the talk have at most so many tokens.
    size: u64,
    answer: Option<Answer>,
    /// Text that is not a whole line yet.
    pending: String,
}

impl Direct {
    /// With `schema` every answer is JSON as it describes it.
    pub fn new(model: &str, key: &Secret, purse: &Purse, instructions: &str, schema: Option<&str>) -> Result<Self, BrainError> {
        Self::with(client(key)?, model, purse, instructions, schema)
    }

    fn with(client: Client, model: &str, purse: &Purse, instructions: &str, schema: Option<&str>) -> Result<Self, BrainError> {
        let output = OutputConfig::new().effort(EffortLevel::Low);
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
            // the next request of the owner begins with the same instructions, whatever is said after them
            system: TextBlockParam::new(instructions).cache_control(CacheControl::ephemeral()),
            output,
            purse: purse.clone(),
            talk: Vec::new(),
            size: ADDED + most(instructions) + schema.map_or(0, most),
            answer: None,
            pending: String::new(),
        })
    }

    /// Only sends the question off; what goes wrong after that is told by `next_line`. What was still coming of the last answer is dropped.
    pub fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.catch_up();
        self.break_off();
        self.pending.clear();
        let size = self.size + most(message) + if picture.is_some() { PICTURE } else { 0 };
        let held = self.purse.hold(size, LEAST_ANSWER, LONGEST_ANSWER).map_err(BrainError::Spent)?;
        let before = (self.talk.len(), std::mem::replace(&mut self.size, size));
        let picture = picture.map(|jpeg| ContentBlockParam::from(ImageBlockParam::from_bytes(jpeg, Base64ImageSourceMediaType::Jpeg)));
        self.talk.push(MessageParam::user([ContentBlockParam::text(message)].into_iter().chain(picture).collect::<Vec<_>>()));
        let params = MessageCreateParams::new(self.model.as_str(), self.talk.clone(), i64::try_from(held.answer).unwrap_or(i64::MAX))
            .system([self.system.clone()])
            .output_config(self.output.clone())
            // the second mark, which the server sets at the end of the talk each time
            .cache_control(CacheControl::ephemeral());
        let longest = (held.answer, held.span);
        let (tell, heard) = unbounded_channel();
        tokio::spawn(attend(self.client.clone(), params, self.purse.clone(), held, tell));
        self.answer = Some(Answer { heard, said: String::new(), before, longest });
        Ok(())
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
                if let Some(answer) = &mut self.answer {
                    answer.said += &text;
                }
                Ok(())
            }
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
        match &message.stop_reason {
            Some(StopReason::EndTurn | StopReason::StopSequence) => {
                self.size = read(&message.usage) + written(&message.usage);
                // the server takes no text back that is empty, and the whole talk would be refused for it from then on
                if message.content.iter().any(|block| matches!(block, ContentBlock::Text(block) if block.text.trim().is_empty())) {
                    self.break_off();
                } else if !message.content.is_empty() {
                    self.talk.push(message.into());
                }
                self.answer = None;
                Ok(())
            }
            // asked again in the same talk it would be refused again
            Some(StopReason::Refusal) => {
                answer.said.clear();
                Err(BrainError::Status { status: 200, body: String::new(), trouble: Trouble::Declined })
            }
            Some(StopReason::SchemaEnforcementFailed) => {
                answer.said.clear();
                Err(BrainError::Refused("the answer did not fit its form".into()))
            }
            Some(StopReason::MaxTokens) if answer.longest.0 < LONGEST_ANSWER => Err(BrainError::Spent(answer.longest.1)),
            _ => Err(BrainError::Stopped("the answer was cut off".into())),
        }
    }
}

/// The library writes whole questions and answers into a detailed log, and nothing of the owner's goes into any.
fn unheard<T: Future>(work: T) -> impl Future<Output = T::Output> {
    work.with_subscriber(NoSubscriber::new())
}

/// One question from its sending to the last sign of its answer. An answer that has begun is heard to its end, whether somebody still wants it or
/// not: how much Claude thought for it is told at the end only, and it is short.
async fn attend(client: Client, params: MessageCreateParams, purse: Purse, mut held: Held, tell: UnboundedSender<Heard>) {
    let begun = tokio::select! {
        begun = send(&client, &params, &purse, held.counts) => begun,
        () = tell.closed() => return,
    };
    let mut stream = match begun {
        Ok(stream) => stream,
        Err(Lost { error, counts }) => {
            held.counts = counts;
            drop(held);
            drop(tell.send(Heard::Failed(error)));
            return;
        }
    };
    held.count_all();
    let over = tokio::time::timeout(WHOLE_ANSWER, hear(&mut stream, &tell)).await.unwrap_or(Err(BrainError::Silent));
    if let Ok(message) = &over {
        let usage = &message.usage;
        held.counts = read(usage) + written(usage);
        info!(fresh = usage.input_tokens, to_cache = usage.cache_creation_input_tokens, from_cache = usage.cache_read_input_tokens, answered = usage.output_tokens, "Claude was asked directly");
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
        if matches!(event, MessageStreamEvent::MessageStop(_)) {
            break;
        }
    }
    stream.message_so_far().cloned().ok_or_else(|| BrainError::Stopped("nothing came".into()))
}

/// Asks until there is an answer or a reason that waiting does not remove. `size` is that of the question.
async fn send(client: &Client, params: &MessageCreateParams, purse: &Purse, size: u64) -> Result<Stream, Lost> {
    let mut pauses = PAUSES.iter();
    loop {
        let error = match unheard(async { client.messages().create_stream(params).accumulate().await }).await {
            Ok(stream) => return Ok(stream),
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
        let counts = if is_unsent || matches!(error, BrainError::Status { .. }) { 0 } else { size };
        let Some(pause) = pauses.next().filter(|_| may_pass) else { return Err(Lost { error, counts }) };
        // this one counts at once, and what is held already is for the next try
        if counts > 0 && let Err(span) = purse.hold(counts, 0, 0) {
            return Err(Lost { error: BrainError::Spent(span), counts });
        }
        warn!(%error, "asking Claude again");
        let asked = match error.trouble() {
            Trouble::Wait { seconds: Some(seconds) } => Duration::from_secs(seconds),
            _ => *pause,
        };
        tokio::time::sleep(asked.max(*pause)).await;
    }
}

fn client(key: &Secret) -> Result<Client, BrainError> {
    // one for all talks, so that a new one goes on over the line that is open already
    static SHARED: OnceLock<Client> = OnceLock::new();
    let shared = match SHARED.get() {
        Some(shared) => shared,
        None => {
            let shared = line(ADDRESS, SILENCE)?;
            SHARED.get_or_init(|| shared)
        }
    };
    with_key(shared, key)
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

fn read(usage: &Usage) -> u64 {
    [Some(usage.input_tokens), usage.cache_creation_input_tokens, usage.cache_read_input_tokens].into_iter().flatten().filter_map(|tokens| u64::try_from(tokens).ok()).sum()
}

fn written(usage: &Usage) -> u64 {
    u64::try_from(usage.output_tokens).unwrap_or_default()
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

    use super::super::purse::Limits;
    use super::*;
    use crate::core::provider::SONNET;

    const KEY: &str = "sk-ant-api03-invented-for-this-test";
    const WORDS: &str = "Halamın doğum gününü takvime yaz";
    const RULES: &str = "You drive an iPhone.";

    const PAUSE: Duration = Duration::from_millis(300);

    enum Play {
        /// Answers with this and hangs up.
        Says(String),
        /// Begins with this, says nothing more and waits until the other side hangs up. Other questions are heard meanwhile.
        Hangs(String),
        /// The same, but goes on with the second part after a while.
        Pauses(String, String),
    }

    struct Question {
        head: String,
        body: String,
    }

    impl Question {
        fn json(&self) -> Value {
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
    async fn server(plays: Vec<Play>) -> (Client, JoinHandle<Vec<Question>>) {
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

    fn stream(events: &[Value]) -> String {
        let events: String = events.iter().map(|event| format!("event: {}\ndata: {event}\n\n", event["type"].as_str().unwrap_or_default())).collect();
        format!("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n{events}")
    }

    /// What was read fresh, written to the cache and read from it.
    const READ: [u64; 3] = [3, 400, 2000];
    /// The same with the answer of `says`.
    const ONE: u64 = READ[0] + READ[1] + READ[2] + 9;

    /// The most that a first question with these words can take.
    fn size_of(words: &str) -> u64 {
        ADDED + most(RULES) + most(words)
    }

    /// A thought, as the server gives it: sealed and without its words, and with something in it that nobody here knows. Then these texts.
    fn beginning(thought: &str, texts: &[&str]) -> Vec<Value> {
        let usage = json!({ "input_tokens": READ[0], "cache_creation_input_tokens": READ[1], "cache_read_input_tokens": READ[2], "output_tokens": 1 });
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
        let mut events = beginning(thought, texts);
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
        Purse::new(Limits { request: 1_000_000, day: 10_000_000 }, 0)
    }

    fn talk(client: Client, purse: &Purse) -> Direct {
        Direct::with(client, SONNET, purse, RULES, None).expect("a talk")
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
        assert_eq!(purse.used(), size_of("bir") + ONE, "the first may have been read and paid for");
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
        assert_eq!(client(&Secret::new(KEY)).expect("a client").base_url(), "https://api.anthropic.com");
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
            assert_eq!(purse.used(), size_of(WORDS) + if is_begun { LONGEST_ANSWER } else { 0 });
            assert_eq!(asked.await.expect("it is hung up on").len(), 1, "it is not asked twice for that");
        }
    }

    #[tokio::test]
    async fn at_the_limit_nothing_more_is_asked() {
        // enough for one answer and not for the question after it
        let nearly = ONE + 1_500;
        for (limits, before, span) in [(Limits { request: nearly, day: 1_000_000 }, 0, Span::Request), (Limits { request: 1_000_000, day: 500_000 + nearly }, 500_000, Span::Day)] {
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
            let longest = asked[0].json()["max_tokens"].as_u64().expect("a number");
            assert!(asked.len() == 1 && (LEAST_ANSWER..nearly).contains(&longest), "an answer is no longer than what is left: {longest}");
        }
    }

    #[tokio::test]
    async fn an_answer_that_the_limit_cuts_off_says_so_and_ends_before_the_half_line() {
        let (client, asked) = server(vec![ended("a", &["open \"Notlar\"\ntap \"Hepsini"], "max_tokens", 2_000)]).await;
        let mut claude = talk(client, &Purse::new(Limits { request: 4_000, day: 1_000_000 }, 0));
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
        assert_eq!(purse.used(), size_of(WORDS) + LONGEST_ANSWER, "as much as it may become");
        asked.await.expect("asked");
        tokio::time::sleep(PAUSE).await;
        assert_eq!(purse.used(), READ.iter().sum::<u64>() + 700);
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
            let mut claude = Direct::with(client.clone(), SONNET, &plenty(), RULES, Some(FORM)).expect("a talk");
            claude.ask("ne bitti?", None).expect("asked");
            let form = claude.whole().await;
            assert!(if is_right { matches!(form.as_deref(), Ok("{\"over\":\n1}")) } else { matches!(form, Err(BrainError::Refused(_))) }, "{form:?}");
        }
        let output = &asked.await.expect("asked")[0].json()["output_config"];
        assert_eq!(output, &json!({ "effort": "low", "format": { "type": "json_schema", "schema": serde_json::from_str::<Value>(FORM).expect("json") } }));
    }

    /// Keeps every line of the most detailed log there is.
    #[derive(Clone, Default)]
    struct Paper(Arc<Mutex<Vec<u8>>>);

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
        let log = tracing_subscriber::fmt().with_max_level(tracing::Level::TRACE).with_writer(paper.clone()).with_ansi(false).finish();
        // the runtime of a test has one thread, so this holds for what it spawns, too
        let _guard = tracing::subscriber::set_default(log);
        let busy = reply("529 Overloaded", "", &error("overloaded_error", WORDS).to_string());
        let (client, _) = server(vec![busy, says("say \"Halana yazdım\""), reply("401 Unauthorized", "", &error("authentication_error", KEY).to_string())]).await;
        let mut claude = talk(client, &plenty());
        claude.ask(WORDS, Some(b"a picture")).expect("asked");
        assert_eq!(lines(&mut claude).await, ["say \"Halana yazdım\""]);
        claude.ask(WORDS, None).expect("asked");
        claude.next_line().await.expect_err("refused");
        let log = String::from_utf8(paper.0.lock().expect("paper").clone()).expect("text");
        assert!(log.contains("asking Claude again") && log.contains("from_cache=2000"), "it does listen: {log}");
        assert!(!log.contains("Hala") && !log.contains(KEY) && !log.contains(RULES) && !log.contains("a-thought"), "{log}");
    }
}
