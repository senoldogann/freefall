//! Claude, through one running Claude Code process per task. It uses the owner's own sign-in and has no tools: whatever
//! a screen says, this process can only answer with text.

use std::path::PathBuf;
use std::process::Stdio;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};

use crate::core::prompt;

#[derive(Debug, thiserror::Error)]
pub enum BrainError {
    #[error("claude could not be started: {0}")]
    Start(std::io::Error),
    #[error("claude stopped before answering: {0}")]
    Stopped(String),
    #[error("claude reported an error: {0}")]
    Refused(String),
}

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
    errors: ChildStderr,
    /// Text that has arrived but is not a whole line yet.
    pending: String,
    is_answering: bool,
}

impl Brain {
    /// Starts the process; it is ready for the first question a second or two later, so start it ahead of time.
    pub fn start(model: &str) -> Result<Self, BrainError> {
        let folder = PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Caches/freefall/brain");
        std::fs::create_dir_all(&folder).map_err(BrainError::Start)?;
        let keep = ["HOME", "PATH", "USER", "LOGNAME", "SHELL", "LANG", "TMPDIR"];
        let mut process = Command::new("claude")
            .args(["-p", "--verbose", "--input-format", "stream-json", "--output-format", "stream-json", "--include-partial-messages"])
            .args(["--model", model, "--effort", "low", "--system-prompt", prompt::SYSTEM])
            // The owner's settings stay loaded, and with them their hooks.
            .args(["--tools", "", "--strict-mcp-config", "--no-session-persistence"])
            .current_dir(folder)
            // An API key in the shell would silently move the bill away from the subscription.
            .env_clear()
            .envs(keep.iter().filter_map(|name| Some((name, std::env::var(name).ok()?))))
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
        Ok(Self { _process: process, input, output, errors, pending: String::new(), is_answering: false })
    }

    /// Sends a message, with a JPEG if there is one. The answer comes line by line from `next_line`.
    pub async fn ask(&mut self, message: &str, picture: Option<&[u8]>) -> Result<(), BrainError> {
        while self.next_line().await?.is_some() {}
        let mut content = vec![json!({ "type": "text", "text": message })];
        content.extend(picture.map(|jpeg| {
            json!({ "type": "image", "source": { "type": "base64", "media_type": "image/jpeg", "data": BASE64.encode(jpeg) } })
        }));
        let line = format!("{}\n", json!({ "type": "user", "message": { "role": "user", "content": content } }));
        self.input.write_all(line.as_bytes()).await.map_err(|error| BrainError::Stopped(error.to_string()))?;
        self.input.flush().await.map_err(|error| BrainError::Stopped(error.to_string()))?;
        self.is_answering = true;
        Ok(())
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
            let Some(raw) = self.output.next_line().await.map_err(|error| BrainError::Stopped(error.to_string()))? else {
                let mut why = String::new();
                let _ = self.errors.read_to_string(&mut why).await;
                return Err(BrainError::Stopped(why.chars().take(400).collect()));
            };
            let Ok(event) = serde_json::from_str::<Event>(&raw) else { continue };
            match event.kind.as_str() {
                "stream_event" if event.event.delta.kind == "text_delta" => self.pending += &event.event.delta.text,
                "result" if event.is_error => return Err(BrainError::Refused(event.result.chars().take(400).collect())),
                "result" => self.is_answering = false,
                _ => {}
            }
        }
    }
}
