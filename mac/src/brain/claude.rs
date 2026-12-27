//! Claude, through one running Claude Code process per talk. It uses the owner's own sign-in, or a key he gave, and has no
//! tools, except for the one that only searches the internet (`crate::web`).

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};

use super::{BrainError, SILENCE, take_line, take_rest};
use crate::core::account::{Allowance, SignIn};
use crate::core::provider::Secret;

const LONGEST_COMPLAINT: usize = 2000;
/// Claude Code tries ten times before it says that something is wrong, waiting twice as long each time and saying nothing. Whoever
/// waits for an answer with the phone in his hand hears the reason after some five seconds instead.
const MOST_TRIES: &str = "3";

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
    /// What Anthropic answered instead of an answer.
    api_error_status: Option<u16>,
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

pub struct ClaudeCode {
    process: Child,
    input: ChildStdin,
    output: Lines<BufReader<ChildStdout>>,
    /// The end of what it complained about.
    complaints: Arc<Mutex<String>>,
    /// Text that has arrived but is not a whole line yet.
    pending: String,
    /// The last answer as a whole, once it is over.
    result: String,
    /// Whether the owner chose to pay by use.
    is_paid: bool,
    is_answering: bool,
    is_interrupted: bool,
    /// How much of the owner's plan was used when it last answered.
    pub allowance: Allowance,
}

impl ClaudeCode {
    /// Starts the process with what it is to be told once.
    pub fn start(model: &str, key: Option<&Secret>, instructions: &str, more: &[&str]) -> Result<Self, BrainError> {
        Self::start_with("", model, key, instructions, more)
    }

    /// The same with tools of Claude Code, by their names.
    pub fn start_with(tools: &str, model: &str, key: Option<&Secret>, instructions: &str, more: &[&str]) -> Result<Self, BrainError> {
        let folder = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Caches/freefall/brain");
        std::fs::create_dir_all(&folder).map_err(BrainError::Start)?;
        let mut command = claude();
        command
            .args(["-p", "--verbose", "--input-format", "stream-json", "--output-format", "stream-json", "--include-partial-messages"])
            .args(["--model", model, "--effort", "low", "--system-prompt", instructions])
            // The owner's settings stay loaded, and with them their hooks.
            .args(["--tools", tools, "--allowedTools", tools, "--strict-mcp-config", "--no-session-persistence"])
            .args(more)
            .current_dir(folder)
            .env("CLAUDE_CODE_DISABLE_CLAUDE_MDS", "1")
            .env("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1")
            .env("ENABLE_CLAUDEAI_MCP_SERVERS", "false")
            .env("CLAUDE_CODE_MAX_RETRIES", MOST_TRIES)
            // Whoever searches reads the pages, too. Without this Haiku does, which writes more than it is asked to.
            .env("CLAUDE_CODE_WEB_SEARCH_MODEL", "inherit")
            // Without this, "@/some/path" on a screen would pull that file off this Mac.
            .env("CLAUDE_CODE_DISABLE_ATTACHMENTS", "1")
            .envs(key.map(|key| ("ANTHROPIC_API_KEY", key.reveal())));
        Self::run(command, key.is_some())
    }

    fn run(mut command: Command, is_paid: bool) -> Result<Self, BrainError> {
        let mut process = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true).spawn().map_err(BrainError::Start)?;
        let (Some(input), Some(output), Some(errors)) = (process.stdin.take(), process.stdout.take(), process.stderr.take()) else {
            return Err(BrainError::Stopped("no pipes".into()));
        };
        let output = BufReader::with_capacity(1 << 16, output).lines();
        let complaints = Arc::new(Mutex::new(String::new()));
        tokio::spawn(listen(errors, complaints.clone()));
        Ok(Self { process, input, output, complaints, pending: String::new(), result: String::new(), is_paid, is_answering: false, is_interrupted: false, allowance: Allowance::default() })
    }

    /// Claude Code ends by itself now and then, for example when the owner signs in with another account.
    pub fn is_running(&mut self) -> bool {
        matches!(self.process.try_wait(), Ok(None))
    }

    /// The whole answer, for whoever has no use for half of it.
    pub async fn whole(&mut self) -> Result<String, BrainError> {
        while self.next_line().await?.is_some() {}
        Ok(std::mem::take(&mut self.result))
    }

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

    pub async fn next_line(&mut self) -> Result<Option<String>, BrainError> {
        loop {
            if let Some(line) = take_line(&mut self.pending) {
                return Ok(Some(line));
            }
            if !self.is_answering {
                return Ok(take_rest(&mut self.pending));
            }
            let raw = tokio::time::timeout(SILENCE, self.output.next_line()).await.map_err(|_| BrainError::Silent)?;
            let Some(raw) = raw.map_err(|error| BrainError::Stopped(error.to_string()))? else {
                return Err(BrainError::Stopped(self.complaints.lock().unwrap_or_else(PoisonError::into_inner).clone()));
            };
            let Ok(event) = serde_json::from_str::<Event>(&raw) else { continue };
            if let Some(key) = event.key.filter(|key| !self.is_paid && key != "none") {
                return Err(BrainError::Costs(key));
            }
            if let Some(allowance) = event.rate_limit_info {
                self.allowance = allowance;
                if self.allowance.is_using_overage && !self.is_paid {
                    return Err(BrainError::Costs("beyond the plan".into()));
                }
            }
            match event.kind.as_str() {
                "stream_event" if event.event.delta.kind == "text_delta" => self.pending += &event.event.delta.text,
                "result" if std::mem::take(&mut self.is_interrupted) => self.is_answering = false,
                "result" if event.is_error => {
                    // nothing more comes, so there is nothing to interrupt before the next question
                    self.is_answering = false;
                    let body = event.result.chars().take(400).collect();
                    return Err(event.api_error_status.map_or_else(|| BrainError::Refused(String::clone(&body)), |status| BrainError::Status { status, body: String::clone(&body) }));
                }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_reason_comes_with_its_number() {
        let answer = async |result: &str| {
            let mut command = Command::new("sh");
            command.args(["-c", "read -r question; printf '%s\\n' \"$1\"", "sh", result]);
            let mut claude = ClaudeCode::run(command, true).expect("started");
            claude.ask("ok?", None).await.expect("asked");
            claude.whole().await
        };
        let refused = answer(r#"{"type":"result","is_error":true,"api_error_status":402,"result":"Credit balance is too low"}"#).await;
        assert!(matches!(refused, Err(BrainError::Status { status: 402, body }) if body == "Credit balance is too low"));
        let broken = answer(r#"{"type":"result","is_error":true,"api_error_status":null,"result":"No connection"}"#).await;
        assert!(matches!(broken, Err(BrainError::Refused(why)) if why == "No connection"));
        assert!(matches!(answer(r#"{"type":"result","is_error":false,"result":"ok"}"#).await.as_deref(), Ok("ok")));
    }

    #[tokio::test]
    async fn after_an_error_the_next_question_does_not_wait_for_the_end_of_the_last() {
        // an interrupt is not answered with a result when nothing is being answered
        let play = r#"read -r question; echo '{"type":"result","is_error":true,"result":"No connection"}'
            while read -r message; do case "$message" in *control_request*) ;; *) echo '{"type":"result","result":"ok"}' ;; esac; done"#;
        let mut command = Command::new("sh");
        command.args(["-c", play]);
        let mut claude = ClaudeCode::run(command, true).expect("started");
        claude.ask("ok?", None).await.expect("asked");
        assert!(matches!(claude.next_line().await, Err(BrainError::Refused(_))));
        let again = async {
            claude.ask("and now?", None).await?;
            claude.whole().await
        };
        let answer = tokio::time::timeout(std::time::Duration::from_secs(5), again).await.expect("nobody waits");
        assert_eq!(answer.expect("answered"), "ok");
    }
}
