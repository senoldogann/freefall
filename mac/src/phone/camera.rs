//! A picture of the screen, held in memory once.
//!
//! iOS sends the screen as a PNG with 16 bits for a colour, 7 MB and more. `idevice` holds it four or five times while it takes the answer
//! apart, and on the phone that is more than a tunnel may take: on 2026-12-27 iOS ended ours in the middle of a request
//! (`JETSAM_REASON_MEMORY_PERPROCESSLIMIT`), and nobody gets in again on mobile data. So the answer is read straight into one buffer here.

use std::ops::Range;
use std::time::Duration;

use idevice::IdeviceError;
use idevice::xpc::{Dictionary, XPCMessage, XPCObject};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::time::Instant;

pub const SERVICE: &str = "com.apple.coredevice.screencaptureservice";

/// The two streams of a RemoteXPC connection: requests go out on the first, answers come on the other.
const ROOT: u32 = 1;
const REPLY: u32 = 3;
/// The kinds of HTTP/2 frames that matter here.
const DATA: u8 = 0;
const HEADERS: u8 = 1;
const RESET: u8 = 3;
const SETTINGS: u8 = 4;
const GO_AWAY: u8 = 7;
const WINDOW_UPDATE: u8 = 8;
/// What RemoteXPC writes on a message: always there, with a body, wants an answer, and the two that open a connection.
const ALWAYS: u32 = 0x1;
const BODY: u32 = 0x100;
const WANTS_ANSWER: u32 = 0x1_0000;
const HELLO: u32 = 0x40_0000;
const OPENED: u32 = 0x201;
/// The kind, the length of the body and the number of a message.
const MESSAGE_HEAD: usize = 24;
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
    pub fn png(&self) -> &[u8] {
        &self.answer[self.at.clone()]
    }
}

fn wrong(what: impl Into<String>) -> IdeviceError {
    IdeviceError::UnexpectedResponse(what.into())
}

fn frame(kind: u8, flags: u8, stream: u32, body: &[u8]) -> Vec<u8> {
    let length = (body.len() as u32).to_be_bytes();
    [&length[1..], &[kind, flags], &stream.to_be_bytes(), body].concat()
}

fn message(flags: u32, body: Option<XPCObject>) -> Result<Vec<u8>, IdeviceError> {
    XPCMessage { flags, message: body, message_id: None }.encode(1)
}

/// What Xcode asks for when it takes a picture. The numbers of the device and of the request can be any.
fn request() -> XPCObject {
    let text = |text: &str| XPCObject::String(text.to_owned());
    let dictionary = |entries: Vec<(&str, XPCObject)>| XPCObject::Dictionary(entries.into_iter().map(|(name, value)| (name.to_owned(), value)).collect::<Dictionary>());
    let version = dictionary(vec![
        ("originalComponentsCount", XPCObject::Int64(2)),
        ("components", XPCObject::Array(vec![XPCObject::UInt64(629), XPCObject::UInt64(3)])),
        ("stringValue", text("629.3")),
    ]);
    dictionary(vec![
        ("CoreDevice.CoreDeviceDDIProtocolVersion", XPCObject::Int64(2)),
        ("CoreDevice.action", dictionary(Vec::new())),
        ("CoreDevice.coreDeviceVersion", version),
        ("CoreDevice.deviceIdentifier", text(&fresh())),
        ("CoreDevice.featureIdentifier", text("com.apple.coredevice.feature.capturescreenshot")),
        ("CoreDevice.input", dictionary(vec![("requestedFormat", text("png"))])),
        ("CoreDevice.invocationIdentifier", text(&fresh())),
        ("CoreDevice.actionIdentifier", text("com.apple.coredevice.action.capturescreenshot")),
    ])
}

fn fresh() -> String {
    let number = format!("{:032X}", rand::random::<u128>());
    [&number[..8], &number[8..12], &number[12..16], &number[16..20], &number[20..]].join("-")
}

/// Asks for the picture on a new connection to the service.
pub async fn take<S: AsyncRead + AsyncWrite + Unpin>(stream: &mut S) -> Result<Picture, IdeviceError> {
    let settings = [&[0, 3][..], &100_u32.to_be_bytes(), &[0, 4], &1_048_576_u32.to_be_bytes()].concat();
    let opening = [
        b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n".to_vec(),
        frame(SETTINGS, 0, 0, &settings),
        frame(WINDOW_UPDATE, 0, 0, &983_041_u32.to_be_bytes()),
        frame(HEADERS, 4, ROOT, &[]),
        frame(DATA, 0, ROOT, &message(ALWAYS, Some(XPCObject::Dictionary(Dictionary::new())))?),
        frame(HEADERS, 4, REPLY, &[]),
        frame(DATA, 0, REPLY, &message(HELLO | ALWAYS, None)?),
        frame(DATA, 0, ROOT, &message(OPENED, None)?),
        frame(DATA, 0, ROOT, &message(ALWAYS | BODY | WANTS_ANSWER, Some(request()))?),
    ];
    stream.write_all(&opening.concat()).await?;
    stream.flush().await?;
    let asked = Instant::now();
    let mut began = asked;
    let mut answer: Vec<u8> = Vec::new();
    loop {
        let mut head = [0; 9];
        stream.read_exact(&mut head).await?;
        let length = u32::from_be_bytes([0, head[0], head[1], head[2]]) as usize;
        let (kind, flags, source) = (head[3], head[4], u32::from_be_bytes([head[5], head[6], head[7], head[8]]));
        match kind {
            DATA if source == REPLY => {
                if answer.is_empty() {
                    began = Instant::now();
                }
                read_on(stream, &mut answer, length).await?;
                more(stream, source, length).await?;
                while let Some(end) = end(&answer)? {
                    if let Some(at) = picture(&answer[..end])? {
                        return Ok(Picture { answer, at, made: began - asked, came: began.elapsed() });
                    }
                    answer.drain(..end);
                }
            }
            RESET | GO_AWAY => return Err(wrong("the phone hung up instead of sending a picture")),
            _ => {
                // nothing else is long
                let mut body = vec![0; length];
                stream.read_exact(&mut body).await?;
                match kind {
                    DATA => more(stream, source, length).await?,
                    SETTINGS if flags & 1 == 0 => {
                        stream.write_all(&frame(SETTINGS, 1, 0, &[])).await?;
                        stream.flush().await?;
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Appends the body of a frame. As soon as it is known how long the message will be, there is room for all of it and for no more.
async fn read_on<S: AsyncRead + Unpin>(stream: &mut S, answer: &mut Vec<u8>, length: usize) -> Result<(), IdeviceError> {
    let start = answer.len();
    let all = body_length(answer).map_or(0, |body| MESSAGE_HEAD.saturating_add(body));
    if all > LARGEST || start + length > LARGEST {
        return Err(wrong(format!("a picture of {} MB is too large", all.max(start + length) >> 20)));
    }
    answer.reserve_exact(all.max(start + length) - start);
    answer.resize(start + length, 0);
    stream.read_exact(&mut answer[start..]).await?;
    Ok(())
}

/// The phone goes on sending only as far as it is allowed to.
async fn more<S: AsyncWrite + Unpin>(stream: &mut S, source: u32, length: usize) -> Result<(), IdeviceError> {
    if length > 0 {
        let length = (length as u32).to_be_bytes();
        stream.write_all(&[frame(WINDOW_UPDATE, 0, 0, &length), frame(WINDOW_UPDATE, 0, source, &length)].concat()).await?;
        stream.flush().await?;
    }
    Ok(())
}

fn body_length(answer: &[u8]) -> Option<usize> {
    let length = answer.get(8..16)?.try_into().ok()?;
    usize::try_from(u64::from_le_bytes(length)).ok()
}

/// Where the first message ends, if all of it is there.
fn end(answer: &[u8]) -> Result<Option<usize>, IdeviceError> {
    let Some(body) = body_length(answer).filter(|_| answer.len() >= MESSAGE_HEAD) else { return Ok(None) };
    let end = MESSAGE_HEAD.checked_add(body).filter(|end| *end <= LARGEST).ok_or_else(|| wrong("the answer is too long"))?;
    Ok((answer.len() >= end).then_some(end))
}

/// Where the picture is in a message. `None`: it says nothing, as the first ones do.
fn picture(message: &[u8]) -> Result<Option<Range<usize>>, IdeviceError> {
    if let Some(start) = message.windows(PNG.len()).position(|bytes| bytes == PNG) {
        let length = message[..start].last_chunk().map(|length| u32::from_le_bytes(*length) as usize);
        let at = length.and_then(|length| Some(start..start.checked_add(length)?)).filter(|at| at.end <= message.len());
        return at.map(Some).ok_or_else(|| wrong("the picture is cut off"));
    }
    match XPCMessage::decode(message)?.message {
        Some(XPCObject::Dictionary(said)) if !said.is_empty() => {
            let why = said.get("CoreDevice.error").map_or_else(|| said.keys().cloned().collect::<Vec<_>>().join(", "), |error| format!("{error:?}"));
            Err(wrong(format!("no picture: {why}")))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(output: Vec<(&str, XPCObject)>) -> Vec<u8> {
        let said = output.into_iter().map(|(name, value)| (name.to_owned(), value)).collect::<Dictionary>();
        message(ALWAYS | BODY, Some(XPCObject::Dictionary(said))).expect("a message")
    }

    fn with(png: &[u8]) -> Vec<u8> {
        let output = [("image".to_owned(), XPCObject::Data(png.to_vec())), ("scale".to_owned(), XPCObject::Int64(3))].into_iter().collect::<Dictionary>();
        answer(vec![("CoreDevice.output", XPCObject::Dictionary(output))])
    }

    /// A phone that sends all of this in frames of this length.
    async fn from(messages: Vec<Vec<u8>>, step: usize) -> Result<Picture, IdeviceError> {
        let (mut mac, mut phone) = tokio::io::duplex(1 << 16);
        let all = messages.concat();
        let sending = tokio::spawn(async move {
            phone.write_all(&frame(SETTINGS, 0, 0, &[])).await?;
            phone.write_all(&frame(DATA, 0, ROOT, &message(ALWAYS, None).expect("a message"))).await?;
            for part in all.chunks(step) {
                phone.write_all(&frame(DATA, 0, REPLY, part)).await?;
                // what the Mac says has to be read, or it cannot say more
                let _ = tokio::time::timeout(std::time::Duration::from_millis(1), phone.read(&mut [0; 4096])).await;
            }
            // it stays on the line
            tokio::io::copy(&mut phone, &mut tokio::io::sink()).await
        });
        let picture = take(&mut mac).await;
        sending.abort();
        picture
    }

    #[tokio::test]
    async fn a_picture_is_held_once_however_it_is_cut() {
        let png: Vec<u8> = PNG.into_iter().chain((0..300_000_u32).map(|at| (at % 251) as u8)).collect();
        let hello = message(HELLO | ALWAYS, None).expect("a message");
        let nothing = answer(Vec::new());
        for step in [7_001, 16_384, 65_000] {
            let picture = from(vec![hello.clone(), nothing.clone(), with(&png)], step).await.expect("a picture");
            assert!(picture.png() == png, "in frames of {step}");
            assert!(picture.answer.capacity() < png.len() + 2 * step + 1_000, "{} for {}", picture.answer.capacity(), png.len());
        }
    }

    #[tokio::test]
    async fn whoever_gets_none_hears_why() {
        let told = |result: Result<Picture, IdeviceError>| result.err().map(|error| error.to_string()).unwrap_or_default();
        let refused = answer(vec![("CoreDevice.error", XPCObject::String("the screen is locked".into()))]);
        assert!(told(from(vec![refused], 16_384).await).contains("the screen is locked"));
        // one that would end the tunnel is not even begun
        let mut endless = with(&PNG);
        endless[8..16].copy_from_slice(&(LARGEST as u64).to_le_bytes());
        assert!(told(from(vec![endless, vec![0; 100]], 16_384).await).contains("too long"));
    }
}
