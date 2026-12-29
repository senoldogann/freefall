//! Shows the owner where something is pressed: a frame around the element, drawn by iOS's own inspector (`ax::inspector`) for a moment.
//!
//! Nobody waits for it. A press goes its way whether the frame comes, comes late or not at all.

use std::sync::Arc;
use std::time::Duration;

use idevice::rsd::RsdHandshake;
use idevice::tcp::handle::AdapterHandle;
use idevice::{Idevice, IdeviceError};
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use tokio::time::Instant;
use tracing::warn;

use super::{Phone, PhoneError, from, open_stream};
use crate::ax::inspector::{self, Inspector};
use crate::ax::session::Session;
use crate::ax::{self, AxError, ObjectRef, Translator};

/// So long a frame stays after the last press. Whatever was pressed has made way for something else by then.
const STAYS: Duration = Duration::from_millis(600);
/// So long the connection stays for the next press. iOS tests every open one once a second (research_notes/2026-12-25-10x-hunt.md).
const KEPT: Duration = Duration::from_secs(10);

/// What is to be framed, when that was asked for, and who knows what the inspector calls it.
struct Wanted<T> {
    object: ObjectRef,
    since: Instant,
    eyes: Arc<T>,
}

/// When it is dropped its connection ends, and with that every frame.
pub(super) struct Marker {
    wanted: mpsc::UnboundedSender<Wanted<Session>>,
    drawing: AbortHandle,
}

impl Marker {
    fn over(tunnel: AdapterHandle, services: RsdHandshake) -> Self {
        let (wanted, asked) = mpsc::unbounded_channel();
        let reach = move || {
            let (tunnel, services) = (tunnel.clone(), services.clone());
            async move { open(&tunnel, &services).await }
        };
        let drawing = tokio::spawn(draw(asked, reach)).abort_handle();
        Self { wanted, drawing }
    }
}

impl Drop for Marker {
    fn drop(&mut self) {
        self.drawing.abort();
    }
}

async fn open(tunnel: &AdapterHandle, services: &RsdHandshake) -> Result<Inspector, PhoneError> {
    let failed = from("inspector");
    let mut service = Idevice::new(open_stream(tunnel, services, inspector::SERVICE).await?, "freefall");
    service.rsd_checkin().await.map_err(&failed)?;
    let stream = service.get_socket().ok_or_else(|| failed(IdeviceError::NoEstablishedConnection))?;
    Ok(Inspector::open(stream).await?)
}

/// Frames one after the other. One that could not be drawn is told and forgotten: the press it belongs to is long done.
async fn draw<T: Translator, F: Future<Output = Result<Inspector, PhoneError>>>(mut wanted: mpsc::UnboundedReceiver<Wanted<T>>, open: impl Fn() -> F) {
    while let Some(first) = wanted.recv().await {
        if let Err(error) = draw_from(first, &mut wanted, open()).await {
            warn!(%error, "what was pressed had no frame");
        }
    }
}

/// Opens the inspector, and goes on until nothing was pressed for a while.
async fn draw_from<T: Translator>(first: Wanted<T>, wanted: &mut mpsc::UnboundedReceiver<Wanted<T>>, opening: impl Future<Output = Result<Inspector, PhoneError>>) -> Result<(), PhoneError> {
    let inspector = opening.await?;
    let (mut next, mut is_shown) = (Some(first), false);
    while let Some(Wanted { object, since, eyes }) = next {
        // while the inspector was opened the page may have gone on
        if since.elapsed() < STAYS {
            if !is_shown {
                inspector.show()?;
                is_shown = true;
            }
            match ax::token(&*eyes, object).await {
                Ok(Some(token)) => inspector.frame(&token)?,
                // it is gone already, or this iOS does not tell
                Ok(None) | Err(AxError::Refused { .. }) => {}
                Err(error) => return Err(error.into()),
            }
        }
        next = tokio::time::timeout(STAYS, wanted.recv()).await.unwrap_or_default();
        if next.is_none() {
            if is_shown {
                inspector.hide()?;
                is_shown = false;
            }
            // a connection that broke meanwhile costs that press its frame
            next = tokio::time::timeout(KEPT, wanted.recv()).await.unwrap_or_default().filter(|_| inspector.is_open());
        }
    }
    Ok(())
}

impl Phone {
    /// Has iOS draw a frame around this element for a moment. Returns at once.
    pub fn mark(&mut self, object: ObjectRef) {
        let marker = self.marker.get_or_insert_with(|| Marker::over(self.route.tunnel.clone(), self.route.services.clone()));
        if marker.wanted.send(Wanted { object, since: Instant::now(), eyes: self.eyes.clone() }).is_err() {
            warn!("nobody frames what is pressed any more");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use futures_util::future::BoxFuture;
    use tokio::io::{AsyncWriteExt, BufReader};

    use super::*;
    use crate::ax::{Data, Request, Response, archive, wire};

    const TOKEN: [u8; 20] = [7; 20];

    /// The screen reader of a phone, which knows every element but the one with the number 9.
    struct Reader;

    impl Translator for Reader {
        async fn ask(&self, request: Request) -> Result<Response, AxError> {
            let is_gone = request.object.is_some_and(|object| object.id == 9);
            Ok(Response { kind: request.kind, notification: 0, error: i64::from(is_gone), result: if is_gone { Data::Null } else { Data::Bytes(TOKEN.to_vec()) } })
        }
    }

    type Told = Arc<Mutex<Vec<(u128, String)>>>;

    /// The inspector of a phone: answers the greeting and notes down what it is told, and when.
    fn inspector(told: Told, start: Instant) -> impl Fn() -> BoxFuture<'static, Result<Inspector, PhoneError>> {
        move || {
            let (ours, theirs) = tokio::io::duplex(1 << 16);
            let told = told.clone();
            told.lock().expect("told").push((start.elapsed().as_millis(), "opened".into()));
            tokio::spawn(async move {
                let (reader, mut writer) = tokio::io::split(theirs);
                let mut reader = BufReader::new(reader);
                while let Ok(message) = wire::read(&mut reader).await {
                    if message.wants_reply {
                        writer.write_all(&wire::answer(&message, 26.into())).await.expect("a host");
                        continue;
                    }
                    let method = message.method().unwrap_or_default();
                    let argument = message.arguments.first().and_then(|argument| archive::decode(argument).ok());
                    let what = match (method.as_str(), argument) {
                        ("deviceInspectorPreviewOnElement:", Some(Data::Map(_))) => "frame",
                        ("deviceInspectorPreviewOnElement:", _) => "no frame",
                        ("deviceInspectorShowVisuals:", Some(Data::Bool(true))) => "show",
                        ("deviceInspectorShowVisuals:", _) => "hide",
                        ("_notifyOfPublishedCapabilities:", _) => continue,
                        (other, _) => panic!("{other} must not be called"),
                    };
                    told.lock().expect("told").push((start.elapsed().as_millis(), what.into()));
                }
                told.lock().expect("told").push((start.elapsed().as_millis(), "closed".into()));
            });
            Box::pin(async move { Ok(Inspector::open(ours).await?) })
        }
    }

    fn told(told: &Told) -> Vec<(u128, String)> {
        std::mem::take(&mut *told.lock().expect("told"))
    }

    fn at(ms: u128, what: &str) -> (u128, String) {
        (ms, what.to_owned())
    }

    #[tokio::test(start_paused = true)]
    async fn a_frame_stays_for_a_moment_and_the_connection_a_little_longer() {
        let (note, start) = (Told::default(), Instant::now());
        let (press, wanted) = mpsc::unbounded_channel();
        tokio::spawn(draw(wanted, inspector(note.clone(), start)));
        let element = |id: u64| Wanted { object: ObjectRef { pid: 7, id, is_app: false }, since: Instant::now(), eyes: Arc::new(Reader) };
        let pressed = |id: u64| assert!(press.send(element(id)).is_ok());

        pressed(1);
        tokio::time::sleep(Duration::from_millis(400)).await;
        // the next press moves it, without hiding it in between
        pressed(2);
        tokio::time::sleep(Duration::from_millis(2_600)).await;
        assert_eq!(told(&note), [at(0, "opened"), at(0, "show"), at(0, "frame"), at(400, "frame"), at(1_000, "no frame"), at(1_000, "hide")]);

        // what is gone already gets none
        pressed(9);
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(told(&note), [at(3_000, "show"), at(3_600, "no frame"), at(3_600, "hide")]);
        tokio::time::sleep(Duration::from_secs(12)).await;
        assert_eq!(told(&note), [at(13_600, "closed")]);

        // and it is opened anew for the next one
        pressed(3);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(told(&note), [at(16_000, "opened"), at(16_000, "show"), at(16_000, "frame")]);
    }

    /// The request ends, breaks off or the app dies: then nobody is left to hide the frame, and iOS does it when the connection ends.
    #[tokio::test(start_paused = true)]
    async fn whatever_ends_the_work_ends_the_connection_and_with_it_the_frame() {
        let (note, start) = (Told::default(), Instant::now());
        let (press, wanted) = mpsc::unbounded_channel();
        let drawing = tokio::spawn(draw(wanted, inspector(note.clone(), start)));
        assert!(press.send(Wanted { object: ObjectRef { pid: 7, id: 1, is_app: false }, since: Instant::now(), eyes: Arc::new(Reader) }).is_ok());
        tokio::time::sleep(Duration::from_millis(100)).await;
        drawing.abort();
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(told(&note), [at(0, "opened"), at(0, "show"), at(0, "frame"), at(100, "closed")]);
    }
}
