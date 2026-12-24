//! Development only: an iOS Simulator behind the same requests an iPhone answers, through the `simbridge` helper.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, oneshot};

use crate::ax::archive::{self, Request, Response};
use crate::ax::{AxError, Translator};

const PATIENCE: Duration = Duration::from_secs(8);

type Waiters = Arc<Mutex<HashMap<u64, oneshot::Sender<Value>>>>;

pub struct Bridge {
    outgoing: mpsc::UnboundedSender<String>,
    waiters: Waiters,
    next_id: AtomicU64,
    _helper: Child,
}

impl Bridge {
    pub fn start(helper: &Path, udid: &str) -> Result<Self, AxError> {
        let mut child = Command::new(helper).arg(udid).stdin(Stdio::piped()).stdout(Stdio::piped()).kill_on_drop(true).spawn()?;
        let (Some(mut stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(AxError::Bridge("started without pipes".into()));
        };
        let (outgoing, mut queue) = mpsc::unbounded_channel::<String>();
        tokio::spawn(async move {
            while let Some(line) = queue.recv().await {
                if stdin.write_all(line.as_bytes()).await.is_err() {
                    break;
                }
            }
        });
        let waiters = Waiters::default();
        tokio::spawn({
            let waiters = waiters.clone();
            async move {
                let mut lines = BufReader::new(stdout).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let Ok(message) = serde_json::from_str::<Value>(&line) else { continue };
                    let waiter = message["id"].as_u64().and_then(|id| waiters.lock().unwrap_or_else(PoisonError::into_inner).remove(&id));
                    if let Some(waiter) = waiter {
                        let _ = waiter.send(message);
                    }
                }
                waiters.lock().unwrap_or_else(PoisonError::into_inner).clear();
            }
        });
        Ok(Self { outgoing, waiters, next_id: AtomicU64::new(1), _helper: child })
    }

    pub async fn send(&self, mut message: Value) -> Result<Value, AxError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        message["id"] = json!(id);
        let (reply, answer) = oneshot::channel();
        self.waiters.lock().unwrap_or_else(PoisonError::into_inner).insert(id, reply);
        self.outgoing.send(format!("{message}\n")).map_err(|_| AxError::Closed)?;
        let answer = tokio::time::timeout(PATIENCE, answer).await.map_err(|_| AxError::Timeout(-1))?.map_err(|_| AxError::Closed)?;
        match answer["error"].as_str() {
            Some(error) => Err(AxError::Bridge(error.to_owned())),
            None => Ok(answer),
        }
    }
}

impl Translator for Bridge {
    async fn ask(&self, request: Request) -> Result<Response, AxError> {
        let answer = self.send(json!({ "ax": BASE64.encode(archive::encode_request(&request)) })).await?;
        let bytes = BASE64.decode(answer["ax"].as_str().unwrap_or_default()).map_err(|error| AxError::Bridge(error.to_string()))?;
        archive::decode_response(&bytes)
    }
}
