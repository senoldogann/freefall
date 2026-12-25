//! Models other than the owner's Claude plan, through the one interface nearly all of them speak: OpenAI's chat completions
//! with a streamed answer. They remember nothing, so the whole talk goes along with every question.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use futures_util::StreamExt;
use futures_util::stream::BoxStream;
use reqwest::{Client, Response, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};
use tracing::warn;

use crate::brain::BrainError;

const TIME_TO_CONNECT: Duration = Duration::from_secs(5);
/// A model that thinks sends nothing for a while; without anything for this long it will not answer any more.
const SILENCE: Duration = Duration::from_secs(25);
/// Waiting longer helps nobody who is waiting for his phone.
const PAUSES: [Duration; 2] = [Duration::from_millis(300), Duration::from_millis(1200)];

/// Where a model is asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoint {
    /// Up to and without "/chat/completions".
    pub base: String,
    /// None for one that runs on this Mac.
    pub key: Option<String>,
    pub model: String,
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
    answer: Option<Answer>,
}

/// An answer that is still coming in.
struct Answer {
    bytes: BoxStream<'static, reqwest::Result<Vec<u8>>>,
    /// What has arrived but is not a whole event yet.
    raw: Vec<u8>,
    /// Text that is not a whole line yet.
    pending: String,
    all: String,
    is_over: bool,
}

impl Chat {
    pub fn new(endpoint: Endpoint, instructions: &str) -> Result<Self, BrainError> {
        let client = client()?;
        Ok(Self { client, endpoint, messages: vec![json!({ "role": "system", "content": instructions })], answer: None })
    }

    /// Sends a message, with a JPEG if there is one. What was still coming of the last answer is dropped.
    pub async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.keep_answer();
        let content = match picture {
            None => json!(message),
            Some(jpeg) => json!([
                { "type": "text", "text": message },
                { "type": "image_url", "image_url": { "url": format!("data:image/jpeg;base64,{}", BASE64.encode(jpeg)) } }
            ]),
        };
        self.messages.push(json!({ "role": "user", "content": content }));
        let body = json!({ "model": self.endpoint.model, "messages": self.messages, "stream": true, "reasoning_effort": "low" });
        let response = self.send(&body).await?;
        let bytes = response.bytes_stream().map(|part| part.map(|bytes| bytes.to_vec())).boxed();
        self.answer = Some(Answer { bytes, raw: Vec::new(), pending: String::new(), all: String::new(), is_over: false });
        Ok(())
    }

    /// The next whole line of the answer, as soon as it is written. `None` when the answer is over.
    pub async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        let Some(answer) = &mut self.answer else { return Ok(None) };
        let line = answer.next_line().await?;
        if line.is_none() {
            self.keep_answer();
        }
        Ok(line)
    }

    /// The model has to know what it has said, also if nobody heard it to the end.
    fn keep_answer(&mut self) {
        if let Some(answer) = self.answer.take().filter(|answer| !answer.all.is_empty()) {
            self.messages.push(json!({ "role": "assistant", "content": answer.all }));
        }
    }

    async fn send(&self, body: &Value) -> Result<Response, BrainError> {
        let mut pauses = PAUSES.iter();
        loop {
            let request = self.client.post(format!("{}/chat/completions", self.endpoint.base)).json(body);
            let request = if let Some(key) = &self.endpoint.key { request.bearer_auth(key) } else { request };
            let (error, may_pass) = match request.send().await {
                Ok(response) if response.status().is_success() => return Ok(response),
                Ok(response) => {
                    let status = response.status();
                    (refusal(status, &response.text().await.unwrap_or_default()), status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error())
                }
                Err(error) => (BrainError::Stopped(error.without_url().to_string()), true),
            };
            match pauses.next().filter(|_| may_pass) {
                Some(pause) => {
                    warn!(%error, model = self.endpoint.model, "asking the model again");
                    tokio::time::sleep(*pause).await;
                }
                None => return Err(error),
            }
        }
    }
}

impl Answer {
    async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        loop {
            if let Some((line, rest)) = self.pending.split_once('\n') {
                let (line, rest) = (line.trim().to_owned(), rest.to_owned());
                self.pending = rest;
                if line.is_empty() {
                    continue;
                }
                return Ok(Some(line));
            }
            if self.is_over {
                let last = std::mem::take(&mut self.pending);
                return Ok(Some(last.trim().to_owned()).filter(|line| !line.is_empty()));
            }
            match tokio::time::timeout(SILENCE, self.bytes.next()).await.map_err(|_| BrainError::Silent)? {
                Some(Ok(bytes)) => self.raw.extend(bytes),
                Some(Err(error)) => return Err(BrainError::Stopped(error.without_url().to_string())),
                None => self.is_over = true,
            }
            while let Some(end) = self.raw.iter().position(|byte| *byte == b'\n') {
                let line: Vec<u8> = self.raw.drain(..=end).collect();
                self.take(String::from_utf8_lossy(&line).trim())?;
            }
        }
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
            return Err(BrainError::Refused(error.to_string().chars().take(400).collect()));
        }
        for text in chunk.choices.into_iter().filter_map(|choice| choice.delta.content) {
            self.pending += &text;
            self.all += &text;
        }
        Ok(())
    }
}

fn client() -> Result<Client, BrainError> {
    Client::builder().connect_timeout(TIME_TO_CONNECT).build().map_err(|error| BrainError::Stopped(error.to_string()))
}

fn refusal(status: StatusCode, body: &str) -> BrainError {
    BrainError::Refused(format!("{status}: {}", body.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(400).collect::<String>()))
}

/// The names of the models a key may use, which also shows whether the key is right.
pub async fn models(base: &str, key: Option<&str>) -> Result<Vec<String>, BrainError> {
    let request = client()?.get(format!("{base}/models")).timeout(SILENCE);
    let request = if let Some(key) = key { request.bearer_auth(key) } else { request };
    let response = request.send().await.map_err(|error| BrainError::Stopped(error.without_url().to_string()))?;
    if !response.status().is_success() {
        let status = response.status();
        return Err(refusal(status, &response.text().await.unwrap_or_default()));
    }
    let models: Models = response.json().await.map_err(|error| BrainError::Refused(format!("no list of models: {}", error.without_url())))?;
    Ok(models.data.into_iter().map(|model| model.id).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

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

    #[tokio::test]
    async fn lines_come_whole_and_the_talk_is_remembered() {
        let (base, asked) = server(vec![streamed(&["open \"Say", "at\"\nta", "p \"Alarm\"\n", "done"]), streamed(&["done \"ş\""])]).await;
        let mut chat = Chat::new(Endpoint { base, key: Some("secret".into()), model: "some".into() }, "rules").expect("a chat");
        chat.ask("alarm", None).await.expect("sent");
        assert_eq!(lines(&mut chat).await, ["open \"Sayat\"", "tap \"Alarm\"", "done"]);
        chat.ask("again", Some(b"jpeg")).await.expect("sent");
        assert_eq!(lines(&mut chat).await, ["done \"ş\""]);
        let asked = asked.await.expect("both were asked");
        assert!(asked[0].contains("authorization: Bearer secret") && asked[0].contains("rules"));
        assert!(asked[1].contains("tap \\\"Alarm\\\"") && asked[1].contains("data:image/jpeg;base64,"));
    }

    #[tokio::test]
    async fn a_busy_server_is_asked_again_and_a_wrong_key_is_not() {
        let refused = |status: &str| format!("HTTP/1.1 {status}\r\nContent-Length: 4\r\nConnection: close\r\n\r\nnope");
        let (base, asked) = server(vec![refused("503 Service Unavailable"), streamed(&["done"])]).await;
        let mut chat = Chat::new(Endpoint { base, key: None, model: "some".into() }, "rules").expect("a chat");
        chat.ask("hi", None).await.expect("sent the second time");
        assert_eq!(asked.await.expect("asked").len(), 2);
        let (base, asked) = server(vec![refused("401 Unauthorized")]).await;
        let mut chat = Chat::new(Endpoint { base, key: Some("wrong".into()), model: "some".into() }, "rules").expect("a chat");
        assert!(matches!(chat.ask("hi", None).await, Err(BrainError::Refused(why)) if why.starts_with("401")));
        assert_eq!(asked.await.expect("asked").len(), 1);
    }
}
