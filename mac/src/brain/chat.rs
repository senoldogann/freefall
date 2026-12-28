//! Models other than the owner's Claude plan, through the one interface nearly all of them speak: OpenAI's chat completions
//! with a streamed answer. They remember nothing, so the text of the talk and its latest picture go with every question.

use std::sync::OnceLock;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use reqwest::{Client, RequestBuilder, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::task::JoinHandle;
use tracing::warn;

use super::{BrainError, SILENCE, take_line, take_rest};
use crate::core::provider::{self, Secret, Trouble};

/// In the place of a picture that was sent before.
const GONE: &str = "[there was a picture here]";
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
    /// Whether it may be told to think only a little. Models that cannot think refuse such a question.
    pub takes_effort: bool,
}

#[derive(Deserialize)]
struct Chunk {
    #[serde(default)]
    choices: Vec<Choice>,
    error: Option<Value>,
}

#[derive(Deserialize)]
struct Choice {
    #[serde(default)]
    delta: Delta,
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
}

pub struct Chat {
    client: Client,
    endpoint: Endpoint,
    messages: Vec<Value>,
    /// The form the answers have to have, if any.
    form: Option<Value>,
    answer: Option<Answer>,
}

/// A question on its way. It goes on while nobody waits for it, and whoever drops it hangs up.
struct Asked(JoinHandle<Result<Response, BrainError>>);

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
    all: String,
    is_over: bool,
}

impl Chat {
    /// With `schema` every answer is JSON as it describes it.
    pub fn new(endpoint: Endpoint, instructions: &str, schema: Option<&str>) -> Result<Self, BrainError> {
        let read = |schema: &str| serde_json::from_str::<Value>(schema).map_err(|error| BrainError::Refused(format!("no schema: {error}")));
        let form = schema.map(read).transpose()?.map(|schema| json!({ "type": "json_schema", "json_schema": { "name": "form", "strict": true, "schema": schema } }));
        Ok(Self { client: client()?, endpoint, messages: vec![json!({ "role": "system", "content": instructions })], form, answer: None })
    }

    /// Only sends the question off. Whoever waited here until the server began to answer would not hear meanwhile that the owner goes
    /// on speaking. What went wrong is told by `next_line`.
    pub fn ask(&mut self, message: &str, picture: Option<&[u8]>) {
        let body = self.question(message, picture);
        let asked = Asked(tokio::spawn(send(self.client.clone(), self.endpoint.clone(), body)));
        self.answer = Some(Answer { asked: Some(asked), response: None, raw: Vec::new(), pending: String::new(), all: String::new(), is_over: false });
    }

    fn question(&mut self, message: &str, picture: Option<&[u8]>) -> Value {
        self.keep_answer();
        let content = match picture {
            None => json!(message),
            Some(jpeg) => {
                self.forget_old_pictures();
                json!([
                    { "type": "text", "text": message },
                    { "type": "image_url", "image_url": { "url": format!("data:image/jpeg;base64,{}", BASE64.encode(jpeg)) } }
                ])
            }
        };
        self.messages.push(json!({ "role": "user", "content": content }));
        let mut body = json!({ "model": self.endpoint.model, "messages": self.messages, "stream": true });
        if self.endpoint.takes_effort {
            body["reasoning_effort"] = json!("low");
        }
        if let Some(form) = &self.form {
            body["response_format"] = form.clone();
        }
        body
    }

    /// Of an earlier question with a picture only the words go along. A plain text is understood by those, too, that take no list of parts.
    fn forget_old_pictures(&mut self) {
        for message in &mut self.messages {
            if let Some(text) = message["content"][0]["text"].as_str() {
                message["content"] = json!(format!("{text}\n{GONE}"));
            }
        }
    }

    pub async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        let Some(answer) = &mut self.answer else { return Ok(None) };
        let line = answer.next_line().await?;
        if line.is_none() {
            self.keep_answer();
        }
        Ok(line)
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
        if let Some(answer) = self.answer.take().filter(|answer| !answer.all.is_empty()) {
            self.messages.push(json!({ "role": "assistant", "content": answer.all }));
        }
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
                None => self.is_over = true,
            }
            while let Some(end) = self.raw.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = self.raw.drain(..=end).collect();
                self.take(String::from_utf8_lossy(&line).trim())?;
            }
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
        self.response = Some(begun?);
        Ok(())
    }

    /// One line of the stream: "data: {…}", "data: [DONE]", or a sign of life.
    fn take(&mut self, line: &str) -> Result<(), BrainError> {
        let Some(data) = line.strip_prefix("data:").map(str::trim) else { return Ok(()) };
        if data == "[DONE]" {
            self.is_over = true;
            return Ok(());
        }
        let Ok(chunk) = serde_json::from_str::<Chunk>(data) else { return Ok(()) };
        if let Some(error) = chunk.error {
            // an error in the stream is a refusal like any other; its words may name the account, so they stay out
            let status = error.get("code").and_then(Value::as_u64).and_then(|code| u16::try_from(code).ok()).unwrap_or(UNSAID);
            let trouble = provider::refusal(status, &error.to_string(), None);
            return Err(BrainError::Status { status, body: String::new(), trouble });
        }
        for text in chunk.choices.into_iter().filter_map(|choice| choice.delta.content) {
            self.pending += &text;
            self.all += &text;
        }
        Ok(())
    }
}

async fn send(client: Client, endpoint: Endpoint, body: Value) -> Result<Response, BrainError> {
    let mut pauses = PAUSES.iter();
    loop {
        let request = client.post(format!("{}/chat/completions", endpoint.base)).json(&body);
        let (error, may_pass) = match signed(request, endpoint.key.as_ref()).send().await {
            Ok(response) if response.status().is_success() => return Ok(response),
            Ok(response) => {
                let error = refusal(response).await;
                let may_pass = error.trouble().may_pass();
                (error, may_pass)
            }
            Err(error) => (stopped(error), true),
        };
        match pauses.next().filter(|_| may_pass) {
            Some(pause) => {
                warn!(%error, model = endpoint.model, "asking the model again");
                // as long as it asked for, if that is short; nobody waits longer for his phone
                let asked = match error.trouble() {
                    Trouble::Wait { seconds: Some(seconds) } => Duration::from_secs(seconds),
                    _ => *pause,
                };
                tokio::time::sleep(asked.max(*pause)).await;
            }
            None => return Err(error),
        }
    }
}

/// One for all talks, so that a new one goes on over the line that is open already.
fn client() -> Result<Client, BrainError> {
    static SHARED: OnceLock<Client> = OnceLock::new();
    if let Some(client) = SHARED.get() {
        return Ok(client.clone());
    }
    let client = Client::builder().connect_timeout(TIME_TO_CONNECT).build().map_err(stopped)?;
    Ok(SHARED.get_or_init(|| client).clone())
}

fn signed(request: RequestBuilder, key: Option<&Secret>) -> RequestBuilder {
    if let Some(key) = key { request.bearer_auth(key.reveal()) } else { request }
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
    let body = if [401, 403].contains(&status) { String::new() } else { body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect() };
    BrainError::Status { status, body, trouble }
}

/// The names of the models a key may use, which also shows whether the key is right.
pub async fn models(base: &str, key: Option<&Secret>) -> Result<Vec<String>, BrainError> {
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
    // Gemini lists "models/gemini-3" and calls it "gemini-3" everywhere else
    Ok(models.data.into_iter().map(|model| model.id.trim_start_matches("models/").to_owned()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;
    use tokio::sync::Notify;

    /// Answers one request after the other with these texts and hands over what was asked.
    async fn server(answers: Vec<String>) -> (String, tokio::task::JoinHandle<Vec<String>>) {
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
                stream.write_all(answer.as_bytes()).await.expect("an answer");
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

    #[test]
    fn only_the_last_picture_goes_with_the_talk() {
        let mut chat = Chat::new(Endpoint { base: "https://example.invalid/v1".into(), key: None, model: "some".into(), takes_effort: false }, "rules", None).expect("a chat");
        chat.question("first", Some(b"one"));
        let second = chat.question("second", Some(b"two"));
        assert_eq!(second["messages"][1]["content"], format!("first\n{GONE}"));
        assert_eq!(second["messages"][2]["content"][1]["image_url"]["url"], format!("data:image/jpeg;base64,{}", BASE64.encode("two")));
        // a question without one is still about the last
        assert_eq!(chat.question("third", None).to_string().matches("data:image/jpeg").count(), 1);
    }

    #[tokio::test]
    async fn lines_come_whole_and_the_talk_is_remembered() {
        let (base, asked) = server(vec![streamed(&["open \"Say", "at\"\nta", "p \"Alarm\"\n", "done"]), streamed(&["done \"ş\""])]).await;
        let mut chat = Chat::new(Endpoint { base, key: Some(Secret::new("secret")), model: "some".into(), takes_effort: true }, "rules", None).expect("a chat");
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
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), takes_effort: false }, "rules", None).expect("a chat");
        chat.ask("hi", None);
        assert_eq!(lines(&mut chat).await, ["done"], "the second time");
        assert_eq!(asked.await.expect("asked").len(), 2);
        let (base, asked) = server(vec![refused("401 Unauthorized")]).await;
        let mut chat = Chat::new(Endpoint { base, key: Some(Secret::new("wrong")), model: "some".into(), takes_effort: true }, "rules", None).expect("a chat");
        chat.ask("hi", None);
        assert!(matches!(chat.next_line().await, Err(BrainError::Status { status: 401, .. })));
        assert!(matches!(chat.next_line().await, Ok(None)), "it is told once");
        assert_eq!(asked.await.expect("asked").len(), 1);
    }

    #[tokio::test]
    async fn a_limit_that_lasts_is_asked_once_and_names_nobody() {
        let body = r#"{"error":{"message":"org invented-account reached its monthly limit","code":"organization_spend_limit_exceeded"}}"#;
        let answer = format!("HTTP/1.1 429 Too Many Requests\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let (base, asked) = server(vec![answer]).await;
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), takes_effort: false }, "rules", None).expect("a chat");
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
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), takes_effort: false }, "rules", None).expect("a chat");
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
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), takes_effort: false }, "rules", None).expect("a chat");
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
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into(), takes_effort: false }, "rules", None).expect("a chat");
        // returns at once, and the question goes out all the same
        chat.ask("hi", None);
        came.notified().await;
        drop(chat);
        tokio::time::timeout(Duration::from_secs(5), hung_up.notified()).await.expect("nobody is left on the line");
    }
}
