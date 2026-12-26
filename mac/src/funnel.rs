//! Reaches the phone even when its own VPN (`ios/Route`) has switched Tailscale off: Tailscale Funnel brings HTTPS on port 8443
//! to this local listener (`127.0.0.1:8794`).
//!
//! Two paths exist here and nothing else:
//! - `/ws`: a WebSocket (RFC 6455) carrying the same JSON lines and HMAC-SHA256 mutual greeting as `crate::companion`. Nobody
//!   without the 32-byte key in the Keychain gets anything.
//! - `/u/<token>/*`: the phone's OTA update files (`index.html`, `manifest.plist`, `Freefall.ipa`, `Freefall5G.shortcut`), served
//!   only when `<token>` matches the 128-bit random token written by `tools/by-link.sh`.

use std::net::Ipv4Addr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine as _;
use idevice::ReadWrite;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tracing::info;

/// Where Tailscale Funnel proxies `https://<host>:8443`.
pub const PORT: u16 = 8794;
pub const HTTPS_PORT: u16 = 8443;
const READ_HEADER_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_HEADER_BYTES: usize = 8192;
const MAX_FRAME_BYTES: usize = 16 * 1024 * 1024;
const DUPLEX_BUF: usize = 256 * 1024;

/// Accepts authenticated WebSocket calls arriving through Tailscale Funnel.
pub struct Funnel {
    calls: Option<mpsc::UnboundedReceiver<Box<dyn ReadWrite>>>,
    url: Option<String>,
}

impl Funnel {
    pub fn silent() -> Self {
        Self { calls: None, url: None }
    }

    /// Starts listening on `127.0.0.1:8794` and serves `/ws` plus tokenized updates from `update_dir`.
    pub async fn open(update_dir: PathBuf, url: Option<String>) -> Self {
        match Self::bind(PORT, update_dir, url).await {
            Ok(funnel) => funnel,
            Err(error) => {
                info!(%error, "funnel listener unavailable");
                Self::silent()
            }
        }
    }

    async fn bind(port: u16, update_dir: PathBuf, url: Option<String>) -> std::io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).await?;
        let (tx, rx) = mpsc::unbounded_channel();
        tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else { continue };
                let tx = tx.clone();
                let dir = update_dir.clone();
                tokio::spawn(async move {
                    let _ = handle(stream, dir, tx).await;
                });
            }
        });
        Ok(Self { calls: Some(rx), url })
    }

    /// The public WSS URL (`wss://<host>:8443/ws`) if Funnel is configured on this Mac.
    pub fn url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    /// Next upgraded WebSocket stream from `/ws`.
    pub async fn call(&mut self) -> Box<dyn ReadWrite> {
        match &mut self.calls {
            Some(calls) => match calls.recv().await {
                Some(stream) => stream,
                None => std::future::pending().await,
            },
            None => std::future::pending().await,
        }
    }
}

/// Discovers this Mac's `wss://<dns>:8443/ws` address from Tailscale, if Funnel is enabled on this node.
#[cfg(target_os = "macos")]
pub async fn discover_url() -> Option<String> {
    let bin = if Path::new("/Applications/Tailscale.app/Contents/MacOS/Tailscale").exists() {
        "/Applications/Tailscale.app/Contents/MacOS/Tailscale"
    } else {
        "tailscale"
    };
    let output = tokio::time::timeout(Duration::from_secs(3), tokio::process::Command::new(bin).args(["status", "--json"]).output()).await.ok()?.ok()?;
    if !output.status.success() {
        return None;
    }
    let json: serde_json::Value = serde_json::from_slice(&output.stdout).ok()?;
    let self_node = json.get("Self")?;
    let dns = self_node.get("DNSName")?.as_str()?.trim_end_matches('.');
    if dns.is_empty() {
        return None;
    }
    let has_funnel = self_node.get("Capabilities")?.as_array()?.iter().any(|c| c.as_str() == Some("funnel"));
    has_funnel.then(|| format!("wss://{dns}:{HTTPS_PORT}/ws"))
}

#[cfg(not(target_os = "macos"))]
pub async fn discover_url() -> Option<String> {
    None
}

async fn handle(mut stream: TcpStream, update_dir: PathBuf, calls: mpsc::UnboundedSender<Box<dyn ReadWrite>>) -> std::io::Result<()> {
    let _ = stream.set_nodelay(true);
    let mut header = Vec::with_capacity(1024);
    let mut byte = [0u8; 1];
    let read_headers = async {
        loop {
            if stream.read_exact(&mut byte).await.is_err() {
                return Err(std::io::Error::from(std::io::ErrorKind::UnexpectedEof));
            }
            header.push(byte[0]);
            if header.ends_with(b"\r\n\r\n") {
                return Ok(());
            }
            if header.len() >= MAX_HEADER_BYTES {
                return Err(std::io::Error::from(std::io::ErrorKind::InvalidData));
            }
        }
    };
    if tokio::time::timeout(READ_HEADER_TIMEOUT, read_headers).await.is_err() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&header);
    let mut lines = text.split("\r\n");
    let Some(request_line) = lines.next() else { return Ok(()) };
    let mut parts = request_line.split_whitespace();
    let (Some(method), Some(raw_path)) = (parts.next(), parts.next()) else { return Ok(()) };
    let path = raw_path.split('?').next().unwrap_or(raw_path);
    let mut ws_key = None;
    let mut is_upgrade = false;
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            if key.eq_ignore_ascii_case("sec-websocket-key") {
                ws_key = Some(val.to_owned());
            } else if key.eq_ignore_ascii_case("upgrade") && val.eq_ignore_ascii_case("websocket") {
                is_upgrade = true;
            }
        }
    }

    if method == "GET" && path == "/ws" && is_upgrade
        && let Some(key) = ws_key
    {
        let accept = ws_accept(&key);
        let response = format!(
            "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
        );
        stream.write_all(response.as_bytes()).await?;
        stream.flush().await?;
        let bridge = bridge_websocket(stream);
        let _ = calls.send(bridge);
        return Ok(());
    }

    if (method == "GET" || method == "HEAD")
        && let Some(rest) = path.strip_prefix("/u/")
    {
        serve_update(&mut stream, &update_dir, rest, method == "HEAD").await?;
        return Ok(());
    }

    stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await?;
    Ok(())
}

async fn serve_update(stream: &mut TcpStream, update_dir: &Path, rest: &str, head_only: bool) -> std::io::Result<()> {
    let (token, file) = match rest.split_once('/') {
        Some((token, "")) | Some((token, "/")) => (token, "index.html"),
        Some((token, file)) => (token, file),
        None => (rest, "index.html"),
    };
    let expected = match tokio::fs::read_to_string(update_dir.join("token")).await {
        Ok(value) => value.trim().to_owned(),
        Err(_) => return write_404(stream).await,
    };
    if expected.len() < 16 || !constant_time_eq(token.as_bytes(), expected.as_bytes()) {
        return write_404(stream).await;
    }
    if file.is_empty() || file.contains('/') || file.contains('\\') || file.contains("..") {
        return write_404(stream).await;
    }
    let path = update_dir.join("files").join(file);
    let Ok(meta) = tokio::fs::metadata(&path).await else { return write_404(stream).await };
    if !meta.is_file() {
        return write_404(stream).await;
    }
    let mime = match Path::new(file).extension().and_then(|e| e.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("plist") => "text/xml",
        Some("ipa") => "application/octet-stream",
        Some("shortcut") => "application/x-shortcut",
        _ => "application/octet-stream",
    };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        meta.len()
    );
    stream.write_all(head.as_bytes()).await?;
    if !head_only {
        let mut f = tokio::fs::File::open(&path).await?;
        tokio::io::copy(&mut f, stream).await?;
    }
    stream.flush().await
}

async fn write_404(stream: &mut TcpStream) -> std::io::Result<()> {
    stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Bridges an upgraded RFC 6455 WebSocket to a newline-delimited `ReadWrite` stream for `Companion`.
fn bridge_websocket(socket: TcpStream) -> Box<dyn ReadWrite> {
    let (companion_end, internal_end) = tokio::io::duplex(DUPLEX_BUF);
    let (mut ws_read, mut ws_write) = socket.into_split();
    let (internal_read, mut internal_write) = tokio::io::split(internal_end);
    let (pong_tx, mut pong_rx) = mpsc::unbounded_channel::<Vec<u8>>();

    // Client WebSocket frames -> Companion incoming bytes (guaranteed newline-terminated per frame)
    tokio::spawn(async move {
        let mut message = Vec::new();
        while let Ok(Some(frame)) = read_frame(&mut ws_read).await {
            match frame.opcode {
                0x1 | 0x2 => {
                    message.clear();
                    message.extend_from_slice(&frame.payload);
                    if frame.fin {
                        if !message.ends_with(b"\n") {
                            message.push(b'\n');
                        }
                        if internal_write.write_all(&message).await.is_err() {
                            break;
                        }
                        message.clear();
                    }
                }
                0x0 => {
                    if message.len() + frame.payload.len() > MAX_FRAME_BYTES {
                        break;
                    }
                    message.extend_from_slice(&frame.payload);
                    if frame.fin {
                        if !message.ends_with(b"\n") {
                            message.push(b'\n');
                        }
                        if internal_write.write_all(&message).await.is_err() {
                            break;
                        }
                        message.clear();
                    }
                }
                0x9 => {
                    let _ = pong_tx.send(frame.payload);
                }
                0x8 => break,
                _ => {}
            }
        }
        let _ = internal_write.shutdown().await;
    });

    // Companion outgoing newline-delimited JSON -> Server WebSocket text frames (unmasked)
    tokio::spawn(async move {
        let mut lines = BufReader::new(internal_read).lines();
        loop {
            tokio::select! {
                biased;
                Some(payload) = pong_rx.recv() => {
                    if write_frame(&mut ws_write, 0xA, &payload).await.is_err() {
                        break;
                    }
                }
                line = lines.next_line() => match line {
                    Ok(Some(line)) => {
                        if write_frame(&mut ws_write, 0x1, line.as_bytes()).await.is_err() {
                            break;
                        }
                    }
                    _ => {
                        let _ = write_frame(&mut ws_write, 0x8, &[]).await;
                        break;
                    }
                }
            }
        }
        let _ = ws_write.shutdown().await;
    });

    Box::new(companion_end)
}

struct Frame {
    fin: bool,
    opcode: u8,
    payload: Vec<u8>,
}

async fn read_frame<R: tokio::io::AsyncRead + Unpin>(reader: &mut R) -> std::io::Result<Option<Frame>> {
    let mut head = [0u8; 2];
    match reader.read_exact(&mut head).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let fin = (head[0] & 0x80) != 0;
    let opcode = head[0] & 0x0F;
    let masked = (head[1] & 0x80) != 0;
    let len_code = head[1] & 0x7F;
    let len: usize = match len_code {
        0..=125 => usize::from(len_code),
        126 => {
            let mut ext = [0u8; 2];
            reader.read_exact(&mut ext).await?;
            usize::from(u16::from_be_bytes(ext))
        }
        127 => {
            let mut ext = [0u8; 8];
            reader.read_exact(&mut ext).await?;
            usize::try_from(u64::from_be_bytes(ext)).map_err(|_| std::io::ErrorKind::InvalidData)?
        }
        _ => return Err(std::io::ErrorKind::InvalidData.into()),
    };
    if len > MAX_FRAME_BYTES {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    let mask = if masked {
        let mut key = [0u8; 4];
        reader.read_exact(&mut key).await?;
        Some(key)
    } else {
        None
    };
    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload).await?;
    if let Some(key) = mask {
        for (i, byte) in payload.iter_mut().enumerate() {
            *byte ^= key[i & 3];
        }
    }
    Ok(Some(Frame { fin, opcode, payload }))
}

async fn write_frame<W: tokio::io::AsyncWrite + Unpin>(writer: &mut W, opcode: u8, payload: &[u8]) -> std::io::Result<()> {
    let mut header = Vec::with_capacity(10);
    header.push(0x80 | (opcode & 0x0F));
    let len = payload.len();
    if len < 126 {
        header.push(len as u8);
    } else if len <= usize::from(u16::MAX) {
        header.push(126);
        header.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        header.push(127);
        header.extend_from_slice(&(len as u64).to_be_bytes());
    }
    writer.write_all(&header).await?;
    writer.write_all(payload).await?;
    writer.flush().await
}

/// RFC 6455 Sec-WebSocket-Accept: Base64(SHA-1(key + GUID)).
fn ws_accept(key: &str) -> String {
    const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    let mut input = Vec::with_capacity(key.len() + GUID.len());
    input.extend_from_slice(key.as_bytes());
    input.extend_from_slice(GUID.as_bytes());
    base64::engine::general_purpose::STANDARD.encode(sha1(&input))
}

/// Pure-Rust SHA-1 (FIPS 180-4) used exclusively for the RFC 6455 WebSocket handshake accept header.
fn sha1(data: &[u8]) -> [u8; 20] {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = data.to_vec();
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, &word) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDCu32),
                _ => (b ^ c ^ d, 0xCA62C1D6u32),
            };
            let temp = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(word);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::companion::Companion;
    use crate::store::tests::Folder;

    #[test]
    fn websocket_accept_matches_rfc6455_vector() {
        assert_eq!(ws_accept("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
    }

    async fn send_masked(stream: &mut TcpStream, opcode: u8, payload: &[u8]) {
        let mask = [0x37, 0xFA, 0x21, 0x3D];
        let mut frame = vec![0x80 | opcode];
        if payload.len() < 126 {
            frame.push(0x80 | payload.len() as u8);
        } else {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        }
        frame.extend_from_slice(&mask);
        for (i, &b) in payload.iter().enumerate() {
            frame.push(b ^ mask[i & 3]);
        }
        stream.write_all(&frame).await.expect("written");
        stream.flush().await.expect("flushed");
    }

    #[tokio::test]
    async fn websocket_upgrades_and_authenticates_companion() {
        let folder = Folder::new();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.expect("bound");
        let addr = listener.local_addr().expect("addr");
        drop(listener);
        let mut funnel = Funnel::bind(addr.port(), folder.0.clone(), None).await.expect("funnel");
        let key = [9u8; 32];

        let client = tokio::spawn(async move {
            let mut tcp = TcpStream::connect(addr).await.expect("connected");
            let req = "GET /ws HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n";
            tcp.write_all(req.as_bytes()).await.expect("req");
            let mut resp = vec![0u8; 256];
            let n = tcp.read(&mut resp).await.expect("resp");
            let head = String::from_utf8_lossy(&resp[..n]);
            assert!(head.contains("101 Switching Protocols") && head.contains("s3pPLMBiTxaQ9kYGzzhZRbK+xOo="));

            // Ping -> Pong
            send_masked(&mut tcp, 0x9, b"hi").await;
            let pong = read_frame(&mut tcp).await.expect("pong").expect("frame");
            assert_eq!((pong.opcode, pong.payload.as_slice()), (0xA, b"hi".as_slice()));

            // Companion HMAC handshake over WebSocket
            send_masked(&mut tcp, 0x1, br#"{"type":"hello","nonce":"00aa","is_paired":true}"#).await;
            let hello = read_frame(&mut tcp).await.expect("hello").expect("frame");
            let hello: serde_json::Value = serde_json::from_slice(&hello.payload).expect("json");
            let nonce = hello["nonce"].as_str().expect("nonce");
            use hmac::{Hmac, Mac};
            let mut mac = Hmac::<sha2::Sha256>::new_from_slice(&key).expect("mac");
            mac.update(format!("app-call:{nonce}").as_bytes());
            let proof = crate::companion::hex(&mac.finalize().into_bytes());
            send_masked(&mut tcp, 0x1, format!(r#"{{"type":"proof","proof":"{proof}"}}"#).as_bytes()).await;
            let ready = read_frame(&mut tcp).await.expect("ready").expect("frame");
            assert_eq!(String::from_utf8_lossy(&ready.payload), r#"{"type":"ready"}"#);
        });

        let stream = funnel.call().await;
        let app = Companion::answer_stream(stream, &key).await.expect("authenticated");
        drop(app);
        client.await.expect("client ok");
    }

    #[tokio::test]
    async fn update_files_require_valid_token_and_reject_traversal() {
        let folder = Folder::new();
        std::fs::create_dir_all(folder.0.join("files")).expect("files");
        std::fs::write(folder.0.join("token"), "0123456789abcdef0123456789abcdef").expect("token");
        std::fs::write(folder.0.join("files/index.html"), "<h1>ok</h1>").expect("html");
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.expect("bound");
        let addr = listener.local_addr().expect("addr");
        drop(listener);
        let _funnel = Funnel::bind(addr.port(), folder.0.clone(), None).await.expect("funnel");

        let fetch = |path: String| async move {
            let mut tcp = TcpStream::connect(addr).await.expect("connected");
            tcp.write_all(format!("GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes()).await.expect("sent");
            let mut out = Vec::new();
            tcp.read_to_end(&mut out).await.expect("read");
            String::from_utf8_lossy(&out).into_owned()
        };

        assert!(fetch("/".into()).await.starts_with("HTTP/1.1 404"));
        assert!(fetch("/u/wrongtoken/index.html".into()).await.starts_with("HTTP/1.1 404"));
        assert!(fetch("/u/0123456789abcdef0123456789abcdef/../token".into()).await.starts_with("HTTP/1.1 404"));
        let ok = fetch("/u/0123456789abcdef0123456789abcdef/".into()).await;
        assert!(ok.starts_with("HTTP/1.1 200 OK") && ok.ends_with("<h1>ok</h1>"));
    }
}
