//! The framing `remoteAXService` speaks: messages that call a method by name, with archived arguments.

use std::io::{Error, ErrorKind};

use plist::Value;
use tokio::io::{AsyncRead, AsyncReadExt};

use super::archive;

const MAGIC: u32 = 0x1F3D_5B79;
const HEADER: usize = 32;
const LARGEST: usize = 64 << 20;
/// Where the number of a message is.
pub(super) const NUMBER_AT: usize = 16;

const ACKNOWLEDGE: u8 = 0;
const INVOKE: u8 = 2;
const RETURN: u8 = 3;

/// One message from the phone.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub id: u32,
    pub conversation: u32,
    channel: i32,
    pub wants_reply: bool,
    kind: u8,
    pub arguments: Vec<Vec<u8>>,
    payload: Vec<u8>,
}

impl Message {
    /// The method the phone calls, if this message is a call.
    pub fn method(&self) -> Option<String> {
        if self.kind != INVOKE {
            return None;
        }
        archive::decode(&self.payload).ok().map(|name| name.text())
    }
}

fn frame(id: u32, conversation: u32, channel: i32, wants_reply: bool, kind: u8, arguments: &[Vec<u8>], payload: &[u8]) -> Vec<u8> {
    let mut list = Vec::new();
    for argument in arguments {
        list.extend_from_slice(&0x0a_u32.to_le_bytes()); // no key
        list.extend_from_slice(&2_u32.to_le_bytes()); // bytes
        list.extend_from_slice(&(argument.len() as u32).to_le_bytes());
        list.extend_from_slice(argument);
    }
    let mut body = Vec::new();
    if !arguments.is_empty() {
        for word in [496, 0, list.len() as u32, 0] {
            body.extend_from_slice(&word.to_le_bytes());
        }
        body.append(&mut list);
    }
    let arguments_length = body.len() as u32;
    body.extend_from_slice(payload);

    let mut bytes = Vec::with_capacity(HEADER + 16 + body.len());
    bytes.extend_from_slice(&MAGIC.to_le_bytes());
    bytes.extend_from_slice(&(HEADER as u32).to_le_bytes());
    bytes.extend_from_slice(&0_u16.to_le_bytes()); // fragment 0 of 1
    bytes.extend_from_slice(&1_u16.to_le_bytes());
    bytes.extend_from_slice(&(16 + body.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&id.to_le_bytes());
    bytes.extend_from_slice(&conversation.to_le_bytes());
    bytes.extend_from_slice(&channel.to_le_bytes());
    bytes.extend_from_slice(&u32::from(wants_reply).to_le_bytes());
    bytes.extend_from_slice(&u32::from(kind).to_le_bytes());
    bytes.extend_from_slice(&arguments_length.to_le_bytes());
    bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&0_u32.to_le_bytes());
    bytes.append(&mut body);
    bytes
}

pub fn call(id: u32, method: &str, arguments: &[Vec<u8>], wants_reply: bool) -> Vec<u8> {
    frame(id, 0, 0, wants_reply, INVOKE, arguments, &archive::encode(method.into()))
}

pub fn acknowledge(to: &Message) -> Vec<u8> {
    frame(to.id, to.conversation + 1, to.channel, false, ACKNOWLEDGE, &[], &[])
}

pub fn answer(to: &Message, value: Value) -> Vec<u8> {
    frame(to.id, to.conversation + 1, to.channel, false, RETURN, &[], &archive::encode(value))
}

fn invalid(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, format!("accessibility service: {what}"))
}

/// Reads the next message, joining its fragments.
pub async fn read(stream: &mut (impl AsyncRead + Unpin)) -> std::io::Result<Message> {
    let mut body = Vec::new();
    loop {
        let mut header = [0; HEADER];
        stream.read_exact(&mut header).await?;
        let word = |at: usize| u32::from_le_bytes([header[at], header[at + 1], header[at + 2], header[at + 3]]);
        if word(0) != MAGIC {
            return Err(invalid("not a message"));
        }
        let (fragment, fragments) = (word(8) & 0xffff, word(8) >> 16);
        // the first of several fragments is a header alone
        if fragments > 1 && fragment == 0 {
            continue;
        }
        let length = word(12) as usize;
        if body.len() + length > LARGEST {
            return Err(invalid("message too large"));
        }
        let start = body.len();
        body.resize(start + length, 0);
        stream.read_exact(&mut body[start..]).await?;
        if fragment + 1 >= fragments {
            return parse(word(16), word(20), word(24) as i32, word(28) == 1, &body);
        }
    }
}

fn parse(id: u32, conversation: u32, channel: i32, wants_reply: bool, body: &[u8]) -> std::io::Result<Message> {
    let word = |at: usize| body.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    let (Some(kind), Some(arguments), Some(total)) = (body.first(), word(4), word(8)) else {
        return Err(invalid("message too short"));
    };
    let (Some(list), Some(payload)) = (body.get(16..16 + arguments), body.get(16 + arguments..16 + total)) else {
        return Err(invalid("lengths do not add up"));
    };
    Ok(Message { id, conversation, channel, wants_reply, kind: *kind, arguments: parse_arguments(list), payload: payload.to_vec() })
}

/// The arguments that are bytes; numbers are skipped, nothing here needs them.
fn parse_arguments(list: &[u8]) -> Vec<Vec<u8>> {
    let mut found = Vec::new();
    let mut at = 16; // a header of four words
    let word = |at: usize| list.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    while let Some(kind) = word(at) {
        at += 4;
        match kind {
            0x0a => {}
            1 | 2 => {
                let Some(bytes) = word(at).and_then(|length| list.get(at + 4..at + 4 + length)) else { break };
                at += 4 + bytes.len();
                found.push(bytes.to_vec());
            }
            3 => at += 4,
            4 | 6 => at += 8,
            _ => break,
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_call_is_read_back_as_written() {
        let bytes = call(7, "processDataFromHost:", &[vec![1, 2, 3], vec![]], true);
        let message = read(&mut bytes.as_slice()).await.expect("readable");
        assert_eq!((message.id, message.wants_reply), (7, true));
        assert_eq!(message.method().as_deref(), Some("processDataFromHost:"));
        assert_eq!(message.arguments, vec![vec![1, 2, 3], vec![]]);
        let reply = read(&mut answer(&message, 7.into()).as_slice()).await.expect("readable");
        assert_eq!((reply.id, reply.conversation, reply.method()), (7, 1, None));
    }
}
