//! A picture of the screen, held in memory once.
//!
//! The service Instruments uses for it has the picture ready three times as fast as the one of `devicectl`: 0.32 to 0.42 s instead of 1.0 to 1.1 s for
//! the same page (iOS 27.2, 2026-12-28). Both know nothing but PNG. `idevice` holds an answer five times and more while it takes it apart, and
//! on the phone that is more than a tunnel may take: on 2026-12-27 iOS ended ours in the middle of a request
//! (`JETSAM_REASON_MEMORY_PERPROCESSLIMIT`), and nobody gets in again on mobile data. So the answer is read straight into one buffer here.

use std::ops::Range;
use std::time::Duration;

use idevice::IdeviceError;
use idevice::dvt::message::{Aux, AuxValue, Message, MessageHeader, PayloadHeader};
use plist::{Dictionary, Uid, Value};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::Instant;

const PHOTOGRAPHER: &str = "com.apple.instruments.server.services.screenshot";
/// The channel that is opened for it, and the numbers of our two messages.
const CHANNEL: i32 = 1;
const OPENS: u32 = 1;
const ASKS: u32 = 2;

/// Every piece of a message begins with one of these.
const PIECE_HEAD: usize = 32;
const MAGIC: u32 = 0x1F3D_5B79;
/// More than this does not fit beside everything else on the phone.
const LARGEST: usize = 24 << 20;
const PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// The answer as it came, and where in it the picture is.
pub struct Picture {
    answer: Vec<u8>,
    at: Range<usize>,
    /// From the question to the beginning of the picture, which iOS makes meanwhile, and from there to its end.
    pub made: Duration,
    pub came: Duration,
}

impl Picture {
    /// What stands behind the end of the picture is no part of it, and whoever unpacks it stops there.
    pub fn png(&self) -> &[u8] {
        &self.answer[self.at.clone()]
    }
}

fn wrong(what: impl Into<String>) -> IdeviceError {
    IdeviceError::UnexpectedResponse(what.into())
}

/// A text as `NSKeyedArchiver` packs it.
fn archived(text: &str) -> Result<Vec<u8>, IdeviceError> {
    let top: Dictionary = [("root".to_owned(), Value::Uid(Uid::new(1)))].into_iter().collect();
    let archive: Dictionary = [
        ("$version".to_owned(), Value::from(100_000)),
        ("$archiver".to_owned(), Value::from("NSKeyedArchiver")),
        ("$top".to_owned(), Value::Dictionary(top)),
        ("$objects".to_owned(), Value::Array(vec![Value::from("$null"), Value::from(text)])),
    ]
    .into_iter()
    .collect();
    let mut packed = Vec::new();
    Value::Dictionary(archive).to_writer_binary(&mut packed).map_err(|error| wrong(error.to_string()))?;
    Ok(packed)
}

fn call(number: u32, channel: i32, what: &str, with: Option<Vec<AuxValue>>) -> Vec<u8> {
    let head = MessageHeader::new(0, 1, number, 0, channel, true);
    Message::new(head, PayloadHeader::method_invocation(), with.map(Aux::from_values), Some(Value::from(what))).serialize()
}

/// A piece of a message. The first of several is only a head and tells how long all of them are.
struct Piece {
    number: u16,
    count: u16,
    length: usize,
    /// Which message it belongs to, and whether that answers one of ours.
    message: u32,
    is_answer: bool,
}

impl Piece {
    fn read(head: &[u8; PIECE_HEAD]) -> Result<Self, IdeviceError> {
        let long = |at: usize| u32::from_le_bytes([head[at], head[at + 1], head[at + 2], head[at + 3]]);
        let short = |at: usize| u16::from_le_bytes([head[at], head[at + 1]]);
        if long(0) != MAGIC {
            return Err(wrong("this is no message of Instruments"));
        }
        let length = usize::try_from(long(12)).unwrap_or(usize::MAX);
        if length > LARGEST {
            return Err(wrong(format!("a picture of {} MB is too large", length >> 20)));
        }
        Ok(Self { number: short(8), count: short(10), length, message: long(16), is_answer: long(20) == 1 })
    }

    fn is_only_a_head(&self) -> bool {
        self.count > 1 && self.number == 0
    }

    fn is_last(&self) -> bool {
        self.number + 1 >= self.count
    }
}

/// The picture begins among the first bytes of the answer.
const BEGINNING: usize = 4096;

/// Asks for the picture on a new connection to the service. `made` is told how many bytes it has as soon as it begins to come: from then on the screen may
/// change. An answer that is no picture tells nothing.
pub async fn take<S: AsyncRead + AsyncWrite + Unpin>(stream: &mut S, made: impl FnOnce(usize)) -> Result<Picture, IdeviceError> {
    let opening = call(OPENS, 0, "_requestChannelWithCode:identifier:", Some(vec![AuxValue::U32(CHANNEL.unsigned_abs()), AuxValue::Array(archived(PHOTOGRAPHER)?)]));
    stream.write_all(&[opening, call(ASKS, CHANNEL, "takeScreenshot", None)].concat()).await?;
    stream.flush().await?;
    let asked = Instant::now();
    let mut began = asked;
    let mut answer: Vec<u8> = Vec::new();
    let (mut whole, mut made) = (0, Some(made));
    loop {
        let mut head = [0; PIECE_HEAD];
        stream.read_exact(&mut head).await?;
        let piece = Piece::read(&head)?;
        let is_ours = piece.is_answer && piece.message == ASKS;
        if is_ours && answer.capacity() == 0 {
            began = Instant::now();
            answer.reserve_exact(piece.length);
            whole = piece.length;
        }
        if piece.is_only_a_head() {
            continue;
        }
        if !is_ours {
            // what the phone can do, and that the channel is open; nothing of it is long
            tokio::io::copy(&mut (&mut *stream).take(piece.length as u64), &mut tokio::io::sink()).await?;
            continue;
        }
        let start = answer.len();
        if start + piece.length > LARGEST {
            return Err(wrong("the answer is too long"));
        }
        answer.resize(start + piece.length, 0);
        let beginning = answer.len().min(start.max(BEGINNING));
        stream.read_exact(&mut answer[start..beginning]).await?;
        if start < beginning
            && let Some(at) = beginning_of_picture(&answer[..beginning])
            && let Some(made) = made.take()
        {
            made(whole.saturating_sub(at));
        }
        stream.read_exact(&mut answer[beginning..]).await?;
        if piece.is_last() {
            let start = beginning_of_picture(&answer).ok_or_else(|| wrong(format!("no picture: {}", said(&answer))))?;
            return Ok(Picture { at: start..answer.len(), answer, made: began - asked, came: began.elapsed() });
        }
    }
}

fn beginning_of_picture(answer: &[u8]) -> Option<usize> {
    answer.windows(PNG.len()).position(|bytes| bytes == PNG)
}

/// The texts in an answer that is no picture: what iOS says about why there is none.
fn said(answer: &[u8]) -> String {
    let archive = answer.windows(6).position(|bytes| bytes == b"bplist").and_then(|start| plist::from_bytes::<Value>(&answer[start..]).ok());
    let objects = archive.as_ref().and_then(Value::as_dictionary).and_then(|archive| archive.get("$objects")).and_then(Value::as_array);
    objects.into_iter().flatten().filter_map(Value::as_string).filter(|text| *text != "$null").collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A message as the phone sends it: whole, or as a head and pieces of this length.
    fn sent(number: u32, body: &[u8], step: usize) -> Vec<u8> {
        let head = |piece: u16, count: u16, length: usize| {
            let mut head = MessageHeader::new(piece, count, number, 1, -CHANNEL, false).serialize();
            head[12..16].copy_from_slice(&(length as u32).to_le_bytes());
            head
        };
        if body.len() <= step {
            return [head(0, 1, body.len()), body.to_vec()].concat();
        }
        let count = body.len().div_ceil(step) as u16 + 1;
        let pieces = body.chunks(step).zip(1..).flat_map(|(part, piece)| [head(piece, count, part.len()), part.to_vec()].concat());
        head(0, count, body.len()).into_iter().chain(pieces).collect()
    }

    async fn from(messages: Vec<Vec<u8>>) -> Result<Picture, IdeviceError> {
        let (mut mac, mut phone) = tokio::io::duplex(1 << 16);
        let sending = tokio::spawn(async move {
            phone.write_all(&messages.concat()).await?;
            // it stays on the line
            tokio::io::copy(&mut phone, &mut tokio::io::sink()).await
        });
        let mut told = None;
        let picture = tokio::time::timeout(Duration::from_secs(5), take(&mut mac, |bytes| told = Some(bytes))).await.expect("an end");
        // whoever is told moves the page, so it has to be a picture
        assert_eq!(told, picture.as_ref().ok().map(|picture| picture.png().len()));
        sending.abort();
        picture
    }

    #[tokio::test]
    async fn a_picture_is_held_once_however_it_is_cut() {
        let png: Vec<u8> = PNG.into_iter().chain((0..300_000_u32).map(|at| (at % 251) as u8)).collect();
        let body = [&[3; 16][..], b"bplist00", &png].concat();
        for step in [7_001, 65_000, 1 << 20] {
            // what the phone can do, and that the channel is open, come first
            let picture = from(vec![sent(9, &[2; 900], step), sent(OPENS, &[0; 16], step), sent(ASKS, &body, step)]).await.expect("a picture");
            assert!(picture.png() == png, "in pieces of {step}");
            assert_eq!(picture.answer.capacity(), body.len(), "in pieces of {step}");
        }
    }

    #[tokio::test]
    async fn that_it_is_made_is_told_while_it_still_comes() {
        let body = [&[3; 16][..], &PNG, &[7; 300_000]].concat();
        let message = sent(ASKS, &body, 65_000);
        let (mut mac, mut phone) = tokio::io::duplex(1 << 20);
        let (made, is_made) = tokio::sync::oneshot::channel();
        let taking = tokio::spawn(async move { take(&mut mac, |bytes| _ = made.send(bytes)).await.map(|picture| picture.png().len()) });
        // the rest is on its way
        phone.write_all(&message[..10_000]).await.expect("sent");
        assert_eq!(tokio::time::timeout(Duration::from_secs(5), is_made).await.expect("in time").expect("told"), body.len() - 16);
        assert!(!taking.is_finished());
        phone.write_all(&message[10_000..]).await.expect("sent");
        assert_eq!(taking.await.expect("an end").expect("a picture"), body.len() - 16);
    }

    #[tokio::test]
    async fn whoever_gets_none_hears_why() {
        let told = |result: Result<Picture, IdeviceError>| result.err().map(|error| error.to_string()).unwrap_or_default();
        let refused = [&[4; 16][..], &archived("the screen is locked").expect("packed")].concat();
        assert!(told(from(vec![sent(ASKS, &refused, 1 << 20)]).await).contains("the screen is locked"));
        // one that would end the tunnel is not even begun
        let mut endless = sent(ASKS, &PNG, 1 << 20);
        endless[12..16].copy_from_slice(&(LARGEST as u32 + 1).to_le_bytes());
        assert!(told(from(vec![endless]).await).contains("too large"));
        assert!(told(from(vec![vec![7; 64]]).await).contains("no message"));
    }
}
