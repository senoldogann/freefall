//! The Freefall app on the phone: the owner's words come from it, and what happens goes back to it. The app listens
//! inside the phone only; the Mac reaches it through the channel iOS opens to a paired computer. Any other app on the
//! phone could knock there or pretend to be Freefall, so both sides first prove that they know the same key.

use std::time::Duration;

use hmac::{Hmac, Mac};
use idevice::ReadWrite;
use idevice::usbmuxd::UsbmuxdConnection;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::mpsc;

use crate::consent::Inquiry;
use crate::phone;

const PORT: u16 = 47811;
const TIME_TO_GREET: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FromApp {
    /// `nonce` is for the Mac to prove itself with.
    Hello { nonce: String, is_paired: bool },
    Proof { proof: String },
    /// What was understood so far of a sentence that is still being said.
    Hearing { text: String },
    Task { text: String },
    /// The owner's answer to `ToApp::Ask`.
    Consent { is_given: bool },
    Stop,
    /// Forgets a plan.
    Unplan { id: u32 },
    /// How the app itself is doing.
    Note { text: String },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ToApp {
    Hello { nonce: String, proof: String },
    Ready,
    Working { text: String },
    /// A question the owner answers with yes or no.
    Ask {
        #[serde(flatten)]
        inquiry: Inquiry,
    },
    Done { text: String },
    Answer { text: String },
    Failed { text: String },
    /// What came of something planned, which the app did not ask for itself.
    Report { request: String, text: String, has_worked: bool },
    /// Everything that is planned, whenever that changes.
    Plans { plans: Vec<PlanLine> },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlanLine {
    pub id: u32,
    pub when: String,
    pub task: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    /// The app is not running.
    Absent,
    /// It is there, but does not know this Mac yet.
    Unpaired,
    /// Whoever answered does not know the key.
    Stranger,
}

pub struct Companion {
    pub incoming: mpsc::UnboundedReceiver<FromApp>,
    outgoing: mpsc::UnboundedSender<ToApp>,
}

impl Companion {
    pub async fn connect(udid: &str, key: &[u8]) -> Result<Self, Missing> {
        let stream = knock(udid).await.ok_or(Missing::Absent)?;
        let mut app = Self::over(stream);
        tokio::time::timeout(TIME_TO_GREET, app.greet(key)).await.map_err(|_| Missing::Absent)??;
        Ok(app)
    }

    async fn greet(&mut self, key: &[u8]) -> Result<(), Missing> {
        let Some(FromApp::Hello { nonce, is_paired }) = self.incoming.recv().await else { return Err(Missing::Absent) };
        if !is_paired {
            return Err(Missing::Unpaired);
        }
        let own: [u8; 16] = rand::random();
        let own = hex(&own);
        self.send(ToApp::Hello { nonce: own.clone(), proof: proof(key, "mac", &nonce) });
        match self.incoming.recv().await {
            Some(FromApp::Proof { proof: theirs }) if is_proof(key, "app", &own, &theirs) => {
                self.send(ToApp::Ready);
                Ok(())
            }
            Some(_) => Err(Missing::Stranger),
            // an app that got a wrong proof hangs up
            None => Err(Missing::Stranger),
        }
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

async fn knock(udid: &str) -> Option<Box<dyn ReadWrite>> {
    let device = phone::find(udid).await.ok()?;
    let stream = UsbmuxdConnection::default().await.ok()?.connect_to_device(device.device_id, PORT, "freefall").await.ok()?;
    stream.get_socket()
}

/// The link that tells the app the key, once. Only a paired Mac can open an app at a link from outside.
pub fn pairing_link(key: &[u8]) -> String {
    format!("freefall://pair?key={}", hex(key))
}

/// For tests: has a debug build of the app hear these words.
pub fn rehearsal_link(key: &[u8], words: &str) -> String {
    let words: String = url::form_urlencoded::byte_serialize(words.as_bytes()).collect();
    format!("freefall://rehearse?key={}&words={}", hex(key), words.replace('+', "%20"))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn code(key: &[u8], who: &str, nonce: &str) -> Hmac<Sha256> {
    let mut code = Hmac::<Sha256>::new_from_slice(key).expect("any length will do");
    code.update(format!("{who}:{nonce}").as_bytes());
    code
}

fn proof(key: &[u8], who: &str, nonce: &str) -> String {
    hex(&code(key, who, nonce).finalize().into_bytes())
}

fn is_proof(key: &[u8], who: &str, nonce: &str, proof: &str) -> bool {
    let bytes: Option<Vec<u8>> = (0..proof.len()).step_by(2).map(|at| u8::from_str_radix(proof.get(at..at + 2)?, 16).ok()).collect();
    bytes.is_some_and(|bytes| code(key, who, nonce).verify_slice(&bytes).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_sides_speak_the_same_lines() {
        let read = |line: &str| serde_json::from_str::<FromApp>(line).ok();
        assert_eq!(read(r#"{"type":"task","text":"saat kaç"}"#), Some(FromApp::Task { text: "saat kaç".into() }));
        assert_eq!(read(r#"{"type":"consent","is_given":true}"#), Some(FromApp::Consent { is_given: true }));
        assert_eq!(read(r#"{"type":"stop"}"#), Some(FromApp::Stop));
        assert_eq!(serde_json::to_string(&ToApp::Answer { text: "27.2".into() }).ok().as_deref(), Some(r#"{"type":"answer","text":"27.2"}"#));
    }

    /// The same words and key give this proof in the app's tests, too.
    #[test]
    fn a_proof_holds_for_one_side_and_one_nonce_only() {
        let key = [7; 32];
        let made = proof(&key, "mac", "00ff");
        assert_eq!(made, "5af661d9b145752326bbbd2eefdf356d4f4bc418cab3024bcf084c41cb52879d");
        assert!(is_proof(&key, "mac", "00ff", &made));
        assert!(!is_proof(&key, "app", "00ff", &made));
        assert!(!is_proof(&key, "mac", "00fe", &made));
        assert!(!is_proof(&[8; 32], "mac", "00ff", &made));
        assert!(!is_proof(&key, "mac", "00ff", ""));
    }
}
