//! Claude, through one running Claude Code process per task. It uses the owner's own sign-in and has no tools: whatever
//! a screen says, this process can only answer with text.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};

use crate::core::account::{Allowance, SignIn};

#[derive(Debug, thiserror::Error)]
pub enum BrainError {
    #[error("claude could not be started: {0}")]
    Start(std::io::Error),
    #[error("claude stopped before answering: {0}")]
    Stopped(String),
    #[error("claude said nothing for {} s", SILENCE.as_secs())]
    Silent,
    #[error("claude reported an error: {0}")]
    Refused(String),
    #[error("claude would have to be paid for ({0}), so it is not used")]
    Costs(String),
}

/// A model that thinks still sends signs of life; without any for this long it will not answer any more.
const SILENCE: Duration = Duration::from_secs(25);
const LONGEST_COMPLAINT: usize = 2000;

#[derive(Deserialize)]
struct Event {
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    event: Inner,
    #[serde(default)]
    result: String,
    #[serde(default)]
    is_error: bool,
    /// Where the bill goes: "none" is the owner's plan.
    #[serde(rename = "apiKeySource")]
    key: Option<String>,
    rate_limit_info: Option<Allowance>,
}

#[derive(Deserialize, Default)]
struct Inner {
    #[serde(default)]
    delta: Delta,
}

#[derive(Deserialize, Default)]
struct Delta {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    text: String,
}

pub struct Brain {
    _process: Child,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
    /// The end of what it complained about.
    complaints: Arc<Mutex<String>>,
    /// Text that has arrived but is not a whole line yet.
    pending: String,
    /// The last answer as a whole, once it is over.
    result: String,
    is_answering: bool,
    is_interrupted: bool,
    /// How much of the owner's plan was used when it last answered.
    pub allowance: Allowance,
}

impl Brain {
    /// Starts the process with what it is to be told once; it is ready for the first question a second or two later, so start it ahead of time.
    pub fn start(model: &str, instructions: &str) -> Result<Self, BrainError> {
        Self::launch(model, instructions, &[])
    }

    /// Asks one question whose answer is a form: JSON as `schema` describes it.
    pub async fn fill_in(model: &str, instructions: &str, schema: &str, message: &str) -> Result<String, BrainError> {
        let mut brain = Self::launch(model, instructions, &["--json-schema", schema])?;
        brain.ask(message, None).await?;
        while brain.next_line().await?.is_some() {}
        Ok(std::mem::take(&mut brain.result))
    }

    fn launch(model: &str, instructions: &str, more: &[&str]) -> Result<Self, BrainError> {
        let folder = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Caches/freefall/brain");
        std::fs::create_dir_all(&folder).map_err(BrainError::Start)?;
        let mut process = claude()
            .args(["-p", "--verbose", "--input-format", "stream-json", "--output-format", "stream-json", "--include-partial-messages"])
            .args(["--model", model, "--effort", "low", "--system-prompt", instructions])
            // The owner's settings stay loaded, and with them their hooks.
            .args(["--tools", "", "--strict-mcp-config", "--no-session-persistence"])
            .args(more)
            .current_dir(folder)
            .env("CLAUDE_CODE_DISABLE_CLAUDE_MDS", "1")
            .env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1")
            .env("ENABLE_CLAUDEAI_MCP_SERVERS", "false")
            // Without this, "@/some/path" on a screen would pull that file off this Mac.
            .env("CLAUDE_CODE_DISABLE_ATTACHMENTS", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(BrainError::Start)?;
        let (Some(input), Some(output), Some(errors)) = (process.stdin.take(), process.stdout.take(), process.stderr.take()) else {
            return Err(BrainError::Stopped("no pipes".into()));
        };
        let output = BufReader::with_capacity(1 << 16, output).lines();
        let complaints = Arc::new(Mutex::new(String::new()));
        tokio::spawn(listen(errors, complaints.clone()));
        Ok(Self { _process: process, input, output, complaints, pending: String::new(), result: String::new(), is_answering: false, is_interrupted: false, allowance: Allowance::default() })
    }

    /// Sends a message, with a JPEG if there is one. The answer comes line by line from `next_line`.
    pub async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        self.hush().await?;
        let mut content = vec![json!({ "type": "text", "text": message })];
        content.extend(picture.map(|jpeg| {
            json!({ "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": BASE64.encode(jpeg) } })
        }));
        self.write(&json!({ "type": "user", "message": { "role": "user", "content": content } })).await?;
        self.is_answering = true;
        Ok(())
    }

    /// Nobody wants the rest of the answer. Interrupted, the model is ready again after 0.04 s and remembers what it had
    /// said; the same request is what Anthropic's own SDK sends (Claude Code 2.1.358, 2026-12-25).
    async fn hush(&mut self) -> Result<(), BrainError> {
        if self.is_answering {
            self.is_interrupted = true;
            self.write(&json!({ "type": "control_request", "request_id": "hush", "request": { "subtype": "interrupt" } })).await?;
        }
        while self.next_line().await?.is_some() {}
        Ok(())
    }

    async fn write(&mut self, message: &serde_json::Value) -> Result<(), BrainError> {
        let failed = |error: std::io::Error| BrainError::Stopped(error.to_string());
        self.input.write_all(format!("{message}\n").as_bytes()).await.map_err(failed)?;
        self.input.flush().await.map_err(failed)
    }

    /// The next whole line of the answer, as soon as it is written. `None` when the answer is over.
    pub async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        loop {
            if let Some((line, rest)) = self.pending.split_once('\n') {
                let (line, rest) = (line.trim().to_owned(), rest.to_owned());
                self.pending = rest;
                if line.is_empty() {
                    continue;
                }
                return Ok(Some(line));
            }
            if !self.is_answering {
                let last = std::mem::take(&mut self.pending);
                return Ok(Some(last.trim().to_owned()).filter(|line| !line.is_empty()));
            }
            let raw = tokio::time::timeout(SILENCE, self.output.next_line()).await.map_err(|_| BrainError::Silent)?;
            let Some(raw) = raw.map_err(|error| BrainError::Stopped(error.to_string()))? else {
                return Err(BrainError::Stopped(self.complaints.lock().unwrap_or_else(PoisonError::into_inner).clone()));
            };
            let Ok(event) = serde_json::from_str::<Event>(&raw) else { continue };
            if let Some(key) = event.key.filter(|key| key != "none") {
                return Err(BrainError::Costs(key));
            }
            if let Some(allowance) = event.rate_limit_info {
                self.allowance = allowance;
                if self.allowance.is_using_overage {
                    return Err(BrainError::Costs("beyond the plan".into()));
                }
            }
            match event.kind.as_str() {
                "stream_event" if event.event.delta.kind == "text_delta" => self.pending += &event.event.delta.text,
                "result" if std::mem::take(&mut self.is_interrupted) => self.is_answering = false,
                "result" if event.is_error => return Err(BrainError::Refused(event.result.chars().take(400).collect())),
                "result" => {
                    self.is_answering = false;
                    self.result = event.result;
                }
                _ => {}
            }
        }
    }
}

/// An API key in the shell would silently move the bill away from the subscription, so little of the shell gets through.
fn claude() -> Command {
    let keep = ["HOME", "PATH", "USER", "LOGNAME", "SHELL", "LANG", "TMPDIR"];
    let mut claude = Command::new("claude");
    claude.env_clear().envs(keep.iter().filter_map(|name| Some((name, std::env::var(name).ok()?))));
    claude
}

/// Asks Claude Code how it is signed in.
pub async fn sign_in() -> Result<SignIn, BrainError> {
    // it says so with an exit code of 1 when nobody is signed in, and still tells
    let output = claude().args(["auth", "status", "--json"]).stdin(Stdio::null()).kill_on_drop(true).output();
    let output = tokio::time::timeout(SILENCE, output).await.map_err(|_| BrainError::Silent)?.map_err(BrainError::Start)?;
    serde_json::from_slice(&output.stdout).map_err(|error| BrainError::Stopped(format!("claude auth status said something else: {error}")))
}

/// Reads the error channel all the time: once it is full the process would stop and wait for a reader.
async fn listen(mut errors: ChildStderr, complaints: Arc<Mutex<String>>) {
    let mut bytes = [0; 1024];
    while let Ok(count @ 1..) = errors.read(&mut bytes).await {
        let mut text = complaints.lock().unwrap_or_else(PoisonError::into_inner);
        text.push_str(&String::from_utf8_lossy(&bytes[..count]));
        let surplus = text.chars().count().saturating_sub(LONGEST_COMPLAINT);
        *text = text.chars().skip(surplus).collect();
    }
}
