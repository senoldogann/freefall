//! A way for commands on this Mac to reach the running service, because a phone talks to one program at a time.
//!
//! A line with words is a rehearsal and gets no answer. An empty line and then a request of another program (`crate::programs`) is
//! answered on the same line. A service from before takes that first, empty line for a rehearsal of nothing and hangs up, so it never
//! mistakes what a program wants for words of the owner.

use std::path::PathBuf;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;

use crate::programs::{self, Asked, Call, Told};

/// Whoever is not taken up within this time hears that the phone is busy.
const TIME_TO_TAKE: Duration = Duration::from_secs(2);

/// Inside the owner's own folder, which nobody else on this Mac can enter.
fn path() -> PathBuf {
    crate::store::folder().join("service.sock")
}

/// The sentences the app is to hear as if they had been said, and what other programs ask for. Fails if another service runs already:
/// two of them would take the phone from each other again and again.
pub fn listen() -> std::io::Result<(mpsc::UnboundedReceiver<String>, mpsc::UnboundedReceiver<Call>)> {
    listen_at(path())
}

fn listen_at(path: PathBuf) -> std::io::Result<(mpsc::UnboundedReceiver<String>, mpsc::UnboundedReceiver<Call>)> {
    if std::os::unix::net::UnixStream::connect(&path).is_ok() {
        return Err(std::io::Error::new(std::io::ErrorKind::AddrInUse, "another Freefall service is running"));
    }
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // left over from a service that was killed
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    let (tell, sentences) = mpsc::unbounded_channel();
    let (hand, calls) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            // a program waits for minutes, and the next one must not wait for that
            tokio::spawn(hear(stream, tell.clone(), hand.clone()));
        }
    });
    Ok((sentences, calls))
}

async fn hear(stream: UnixStream, sentences: mpsc::UnboundedSender<String>, calls: mpsc::UnboundedSender<Call>) {
    let mut lines = BufReader::new(stream).lines();
    let Ok(Some(first)) = lines.next_line().await else { return };
    let request = if first.is_empty() { lines.next_line().await.ok().flatten() } else { None };
    let Some(asked) = request.and_then(|line| serde_json::from_str::<Asked>(&line).ok()) else {
        // the service may be ending
        let _ = sentences.send(first);
        return;
    };
    let (tell, mut heard) = mpsc::unbounded_channel();
    if calls.send(Call { asked, tell }).is_err() {
        return;
    }
    let mut told = match tokio::time::timeout(TIME_TO_TAKE, heard.recv()).await {
        Ok(told) => told,
        Err(_) => {
            // closed before it is looked at once more, so that it is taken either here and there or not at all
            heard.close();
            Some(heard.try_recv().unwrap_or_else(|_| Told::not_done(programs::BUSY.into())))
        }
    };
    loop {
        match told {
            Some(Told::Taken) => {}
            Some(answer @ Told::Answer { .. }) => {
                if let Ok(line) = serde_json::to_string(&answer) {
                    // whoever asked may have gone
                    let _ = lines.get_mut().write_all(format!("{line}\n").as_bytes()).await;
                }
                return;
            }
            // the service dropped it: hanging up tells that
            None => return,
        }
        told = tokio::select! {
            told = heard.recv() => told,
            // whoever asked has gone, and dropping `heard` tells the service
            _ = lines.next_line() => return,
        };
    }
}

pub async fn rehearse(words: &str) -> std::io::Result<()> {
    UnixStream::connect(path()).await?.write_all(format!("{}\n", words.replace('\n', " ")).as_bytes()).await
}

/// Has the running service do what another program wants, and waits for what came of it. Dropped, it is taken back.
pub async fn ask(asked: &Asked) -> std::io::Result<Told> {
    let mut stream = UnixStream::connect(path()).await?;
    let request = serde_json::to_string(asked)?;
    stream.write_all(format!("\n{request}\n").as_bytes()).await?;
    let line = BufReader::new(stream).lines().next_line().await?.ok_or(std::io::ErrorKind::UnexpectedEof)?;
    Ok(serde_json::from_str(&line)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A short path: a socket takes no long one.
    fn somewhere() -> PathBuf {
        std::env::temp_dir().join(format!("ff-{:08x}.sock", rand::random::<u32>()))
    }

    async fn send(path: &PathBuf, text: &str) -> UnixStream {
        let mut stream = UnixStream::connect(path).await.expect("it listens");
        stream.write_all(text.as_bytes()).await.expect("written");
        stream
    }

    async fn answer(stream: UnixStream) -> Option<Told> {
        let mut lines = BufReader::new(stream).lines();
        let line = tokio::time::timeout(Duration::from_secs(10), lines.next_line()).await.expect("it answers").expect("read");
        line.map(|line| serde_json::from_str(&line).expect("an answer"))
    }

    const REQUEST: &str = "\n{\"name\":\"Cursor\",\"text\":\"deneme\"}\n";

    #[tokio::test]
    async fn words_are_a_rehearsal_and_a_request_is_answered() {
        let path = somewhere();
        let (mut words, mut calls) = listen_at(path.clone()).expect("free");
        send(&path, "saat kaç\n").await;
        assert_eq!(words.recv().await.as_deref(), Some("saat kaç"));
        let stream = send(&path, REQUEST).await;
        let call = calls.recv().await.expect("a call");
        assert_eq!(call.asked, Asked { name: "Cursor".into(), text: "deneme".into() });
        assert!(call.tell.send(Told::Taken).is_ok() && call.tell.send(Told::done("oldu".into())).is_ok());
        assert_eq!(answer(stream).await, Some(Told::done("oldu".into())));
        assert!(words.try_recv().is_err(), "nothing of a request is heard as words");
    }

    #[tokio::test]
    async fn whoever_is_not_taken_up_hears_busy_and_is_not_done_later() {
        let path = somewhere();
        let (_words, mut calls) = listen_at(path.clone()).expect("free");
        let stream = send(&path, REQUEST).await;
        assert_eq!(answer(stream).await, Some(Told::not_done(programs::BUSY.into())));
        let call = calls.recv().await.expect("it still lies there");
        assert!(call.tell.send(Told::Taken).is_err(), "it must not be begun any more");
    }

    #[tokio::test]
    async fn a_program_that_hangs_up_is_noticed() {
        let path = somewhere();
        let (_words, mut calls) = listen_at(path.clone()).expect("free");
        let stream = send(&path, REQUEST).await;
        let call = calls.recv().await.expect("a call");
        call.tell.send(Told::Taken).expect("it waits");
        drop(stream);
        tokio::time::timeout(Duration::from_secs(5), call.tell.closed()).await.expect("noticed");
    }
}
