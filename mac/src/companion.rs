//! The Freefall app on the phone: the owner's words come from it, and what happens goes back to it. The app listens
//! inside the phone only; the Mac reaches it through the channel iOS opens to a paired computer.

use idevice::ReadWrite;
use idevice::usbmuxd::UsbmuxdConnection;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

use crate::phone;

const PORT: u16 = 47811;

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromApp {
    Hello,
    /// What was understood so far of a sentence that is still being said.
    Hearing { text: String },
    Task { text: String },
    Stop,
    /// How the app itself is doing.
    Note { text: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Ready,
    Working,
    Done,
    Answer,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToApp {
    #[serde(rename = "type")]
    pub kind: Kind,
    pub text: String,
    /// What this is the result of, if the app did not ask for it itself.
    pub request: Option<String>,
}

impl ToApp {
    pub fn ready() -> Self {
        Self::result(Kind::Ready, "")
    }

    pub fn result(kind: Kind, text: &str) -> Self {
        Self { kind, text: text.to_owned(), request: None }
    }
}

pub struct Companion {
    pub incoming: mpsc::UnboundedReceiver<FromApp>,
    outgoing: mpsc::UnboundedSender<ToApp>,
}

impl Companion {
    /// `None` while the app is not running.
    pub async fn connect(udid: &str) -> Option<Self> {
        let device = phone::find(udid).await.ok()?;
        let stream = UsbmuxdConnection::default().await.ok()?.connect_to_device(device.device_id, PORT, "freefall").await.ok()?;
        Some(Self::over(stream.get_socket()?))
    }

    fn over(stream: Box<dyn ReadWrite>) -> Self {
        let (reader, mut writer) = tokio::io::split(stream);
        let (heard, incoming) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                let Ok(message) = serde_json::from_str(&line) else { continue };
                if heard.send(message).is_err() {
                    break;
                }
            }
        });
        let (outgoing, mut queue) = mpsc::unbounded_channel::<ToApp>();
        tokio::spawn(async move {
            while let Some(message) = queue.recv().await {
                let Ok(line) = serde_json::to_string(&message) else { continue };
                if writer.write_all(format!("{line}\n").as_bytes()).await.is_err() || writer.flush().await.is_err() {
                    break;
                }
            }
        });
        Self { incoming, outgoing }
    }

    pub fn send(&self, message: ToApp) {
        // an app that has gone away hears nothing; the task goes on
        let _ = self.outgoing.send(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_speak_the_same_lines() {
        assert_eq!(serde_json::from_str::<FromApp>(r#"{"type":"task","text":"saat kaç"}"#).ok(), Some(FromApp::Task { text: "saat kaç".into() }));
        assert_eq!(serde_json::from_str::<FromApp>(r#"{"type":"stop"}"#).ok(), Some(FromApp::Stop));
        assert_eq!(serde_json::to_string(&ToApp::result(Kind::Answer, "27.2")).ok().as_deref(), Some(r#"{"type":"answer","text":"27.2","request":null}"#));
    }
}
