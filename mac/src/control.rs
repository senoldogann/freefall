//! A way for commands on this Mac to reach the running service, because a phone talks to one program at a time.

use std::path::PathBuf;

use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::mpsc;

/// Inside the owner's own folder, which nobody else on this Mac can enter.
fn path() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Application Support/Freefall/service.sock")
}

/// The sentences the app is to hear as if they had been said. Fails if another service runs already: two of them would
/// take the phone from each other again and again.
pub fn listen() -> std::io::Result<mpsc::UnboundedReceiver<String>> {
    let path = path();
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
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            if let Ok(Some(line)) = BufReader::new(stream).lines().next_line().await
                && tell.send(line).is_err()
            {
                break;
            }
        }
    });
    Ok(sentences)
}

pub async fn rehearse(words: &str) -> std::io::Result<()> {
    UnixStream::connect(path()).await?.write_all(format!("{}\n", words.replace('\n', " ")).as_bytes()).await
}
