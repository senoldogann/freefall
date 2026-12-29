//! The inspector of iOS, which Xcode's Accessibility Inspector uses: it draws a frame around one element, whatever app is in front.
//!
//! It is another service of the same daemon. The one that reads the screen (`session`) answers three methods and none of these (iOS 27.2,
//! `AXAuditDevicesAppRemoteServer` and `XADAuditServer`; research_notes/2026-12-29-faster-hands.md).
//!
//! Never call `deviceInspectorSetMonitoredEventType:` here: with anything but 0 iOS keeps every touch for the inspector and the app gets none.

use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use std::sync::atomic::{AtomicU32, Ordering};

use super::session::{courtesy, greet, send_through};
use super::{AxError, archive, wire};

/// The name the phone lists the service under. It wants a check-in before anything else.
pub const SERVICE: &str = "com.apple.accessibility.axAuditDaemon.remoteserver.shim.remote";

/// While it lives iOS may show a frame. When its connection ends, for whatever reason, iOS takes the frame away by itself (3 ms, simulator).
pub struct Inspector {
    outgoing: mpsc::UnboundedSender<Vec<u8>>,
    next_id: AtomicU32,
    reading: JoinHandle<()>,
}

impl Inspector {
    pub async fn open(stream: impl AsyncRead + AsyncWrite + Send + 'static) -> Result<Self, AxError> {
        let (mut reader, writer) = greet(stream).await?;
        let (outgoing, _) = send_through(writer);
        let reading = tokio::spawn({
            let outgoing = outgoing.clone();
            async move {
                while let Ok(message) = wire::read(&mut reader).await {
                    if courtesy(&message).is_some_and(|reply| outgoing.send(reply).is_err()) {
                        break;
                    }
                }
            }
        });
        Ok(Self { outgoing, next_id: AtomicU32::new(3), reading })
    }

    pub fn is_open(&self) -> bool {
        !self.reading.is_finished()
    }

    fn call(&self, method: &str, argument: Vec<u8>) -> Result<(), AxError> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        self.outgoing.send(wire::call(id, method, &[argument], false)).map_err(|_| AxError::Closed)
    }

    /// Lets frames be seen. iOS draws the one of nothing for it a moment later, so what is to have one is told only after an answer to something else.
    pub fn show(&self) -> Result<(), AxError> {
        self.call("deviceInspectorShowVisuals:", archive::encode(true.into()))
    }

    /// Draws the frame around this element, by its `token`, and around no other one.
    pub fn frame(&self, token: &[u8]) -> Result<(), AxError> {
        self.call("deviceInspectorPreviewOnElement:", archive::encode_element(token))
    }

    pub fn hide(&self) -> Result<(), AxError> {
        self.call("deviceInspectorPreviewOnElement:", archive::encode_nothing())?;
        self.call("deviceInspectorShowVisuals:", archive::encode(false.into()))
    }
}

impl Drop for Inspector {
    fn drop(&mut self) {
        self.reading.abort();
    }
}
