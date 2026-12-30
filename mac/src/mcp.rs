//! The Model Context Protocol over standard input and output, one JSON message a line, with the one tool `ask_iphone`. Written by hand: four
//! methods are needed of it. The versions are those of the official TypeScript library (`types.js` of @modelcontextprotocol/sdk, read
//! 2026-12-30). Claude Code 2.1.358 asks first with `server/discover` of a newer version and, told that there is no such method, goes on
//! with `initialize` (measured the same day).
//!
//! What is done is up to the running service (`crate::programs`); this only passes it on.

use std::collections::HashMap;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::mpsc;
use tokio::task::JoinSet;

use crate::control;
use crate::language::{Both, both};
use crate::programs::{self, Asked, Told};
use crate::store;

/// The newest first: a program that asks for one that is not here is offered that.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const PARSE_ERROR: i32 = -32700;
const INVALID_REQUEST: i32 = -32600;
const NO_SUCH_METHOD: i32 = -32601;
const INVALID_PARAMS: i32 = -32602;

/// So often a program that asked for progress hears that it is still being worked on.
const BETWEEN_PROGRESS: Duration = Duration::from_secs(5);

const TOOL: &str = "ask_iphone";
const DESCRIPTION: &str = "Have the owner's iPhone do something, or find something out on it, as if he asked his assistant there: \"put milk on my shopping list\", \"open the way to this address in Maps\". Give one request in plain words, with everything it needs. It is done by pressing on the phone's screen and can take several minutes. The owner sees it on his phone, and is asked there before anything that cannot be undone; without his yes it is not done. Of something to do you hear only whether it was done. What you ask to find out reaches you only if he says yes to the sentence on his phone; otherwise you hear that he did not want it told.";

const NOT_RUNNING: Both = both("Freefall bu Mac'te çalışmıyor. “freefall install” ile başlat.", "Freefall is not running on this Mac. Start it with \"freefall install\".");
const HUNG_UP: Both = both("Freefall yanıt vermeden kapattı. Eski bir sürüm çalışıyor olabilir: “freefall install” ile yenile.", "Freefall hung up without an answer. An older version may be running: \"freefall install\" replaces it.");

/// Serves the program that started this one, until it closes its end. What is still being done then is taken back.
pub async fn run(input: impl AsyncBufRead + Unpin, mut output: impl AsyncWrite + Unpin) -> std::io::Result<()> {
    let (write, mut written) = mpsc::unbounded_channel::<Value>();
    let mut server = Server { name: String::new(), write, calls: JoinSet::new(), running: HashMap::new() };
    let mut lines = input.split(b'\n');
    loop {
        tokio::select! {
            biased;
            Some(message) = written.recv() => {
                output.write_all(format!("{message}\n").as_bytes()).await?;
                output.flush().await?;
            }
            line = lines.next_segment() => match line? {
                Some(line) => server.hear(&line),
                None => break,
            },
            Some(_) = server.calls.join_next() => {}
        }
    }
    // what was said already is written out; a call that still waits ends with `server`
    while let Ok(message) = written.try_recv() {
        output.write_all(format!("{message}\n").as_bytes()).await?;
    }
    output.flush().await
}

struct Server {
    /// What the program calls itself.
    name: String,
    write: mpsc::UnboundedSender<Value>,
    calls: JoinSet<()>,
    /// The calls under way, by their ids.
    running: HashMap<String, tokio::task::AbortHandle>,
}

impl Server {
    fn hear(&mut self, line: &[u8]) {
        if line.iter().all(u8::is_ascii_whitespace) {
            return;
        }
        let Ok(message) = serde_json::from_slice::<Value>(line) else { return self.fail(Value::Null, PARSE_ERROR, "not a line of JSON") };
        let id = message.get("id").cloned();
        let Some(method) = message.get("method").and_then(Value::as_str) else {
            // an answer to a request, of which this one makes none
            if message.get("result").is_some() || message.get("error").is_some() {
                return;
            }
            return self.fail(id.unwrap_or_default(), INVALID_REQUEST, "no method");
        };
        let params = &message["params"];
        let Some(id) = id else {
            if method == "notifications/cancelled"
                && let Some(call) = self.running.remove(&params["requestId"].to_string())
            {
                call.abort();
            }
            return;
        };
        match method {
            "initialize" => {
                let client = &params["clientInfo"];
                self.name = client["title"].as_str().or(client["name"].as_str()).unwrap_or_default().to_owned();
                let asked = params["protocolVersion"].as_str();
                let version = VERSIONS.iter().find(|version| Some(**version) == asked).unwrap_or(&VERSIONS[0]);
                self.reply(id, json!({"protocolVersion": version, "capabilities": {"tools": {}}, "serverInfo": {"name": "freefall", "version": env!("CARGO_PKG_VERSION")}}));
            }
            "ping" => self.reply(id, json!({})),
            "tools/list" => {
                let schema = json!({"type": "object", "properties": {"request": {"type": "string", "description": "The request in plain words."}}, "required": ["request"]});
                self.reply(id, json!({"tools": [{"name": TOOL, "description": DESCRIPTION, "inputSchema": schema}]}));
            }
            "tools/call" => self.call(id, params),
            _ => self.fail(id, NO_SUCH_METHOD, "no such method"),
        }
    }

    fn call(&mut self, id: Value, params: &Value) {
        if params["name"].as_str() != Some(TOOL) {
            return self.fail(id, INVALID_PARAMS, "no such tool");
        }
        let text = params["arguments"]["request"].as_str().unwrap_or_default().trim();
        if text.is_empty() {
            return self.fail(id, INVALID_PARAMS, "request is missing");
        }
        let asked = Asked { name: self.name.clone(), text: text.to_owned() };
        let token = params["_meta"].get("progressToken").cloned();
        let (write, key) = (self.write.clone(), id.to_string());
        let call = self.calls.spawn(async move {
            let answer = answer(asked);
            tokio::pin!(answer);
            let mut ticks = tokio::time::interval_at(tokio::time::Instant::now() + BETWEEN_PROGRESS, BETWEEN_PROGRESS);
            let mut progress = 0;
            let (text, is_done) = loop {
                tokio::select! {
                    told = &mut answer => break told,
                    _ = ticks.tick(), if token.is_some() => {
                        progress += 1;
                        // it says nothing of what is on the phone
                        let _ = write.send(json!({"jsonrpc": "2.0", "method": "notifications/progress", "params": {"progressToken": token, "progress": progress, "message": "Freefall"}}));
                    }
                }
            };
            let result = json!({"content": [{"type": "text", "text": text}], "isError": !is_done});
            let _ = write.send(json!({"jsonrpc": "2.0", "id": id, "result": result}));
        });
        self.running.insert(key, call);
    }

    fn reply(&self, id: Value, result: Value) {
        // the writer is gone only when the program is
        let _ = self.write.send(json!({"jsonrpc": "2.0", "id": id, "result": result}));
    }

    fn fail(&self, id: Value, code: i32, message: &str) {
        let _ = self.write.send(json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}}));
    }
}

/// What the program is told, and whether it was done.
async fn answer(asked: Asked) -> (String, bool) {
    // the service looks again, and decides
    match store::agents_are_on() {
        Ok(true) => {}
        Ok(false) => return (programs::SWITCHED_OFF.into(), false),
        Err(error) => return (error.to_string(), false),
    }
    match control::ask(&asked).await {
        Ok(Told::Answer { text, is_done }) => (text, is_done),
        Ok(Told::Taken) => (HUNG_UP.into(), false),
        Err(error) if matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused) => (NOT_RUNNING.into(), false),
        Err(error) if error.kind() == std::io::ErrorKind::UnexpectedEof => (HUNG_UP.into(), false),
        Err(error) => (error.to_string(), false),
    }
}
