//! Version 1 companion records. There is deliberately no socket, pairing, proof or JSON handling here.
//! Each verified handshake must supply fresh app and Mac challenges and own exactly one `Records` per end.
//! This pre-shared-key record layer has no forward secrecy if the long-term pairing key is compromised.
//! rustls 0.23.49 supports PSK ticket resumption, not an external PSK for the first handshake.

use chacha20poly1305::aead::{Aead, AeadInPlace, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub const MAX_PLAINTEXT: usize = 8 * 1024 * 1024;
const TAG: usize = 16;

#[derive(Clone, Copy)]
pub enum Channel {
    Entered,
    Called,
}

#[derive(Clone, Copy)]
pub enum Side {
    App,
    Mac,
}

impl Channel {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Entered => "entered",
            Self::Called => "called",
        }
    }

    fn info(self, sender: Side) -> Vec<u8> {
        let direction = match sender {
            Side::App => "app-to-mac",
            Side::Mac => "mac-to-app",
        };
        format!("freefall/companion/v1/{}/{direction}", self.name()).into_bytes()
    }
}

/// All record failures are terminal. No rejected bytes become a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the authenticated record stream cannot continue")]
pub struct RecordError;

struct Lane {
    cipher: ChaCha20Poly1305,
    info: Vec<u8>,
    sequence: u64,
}

struct Active {
    send: Lane,
    receive: Lane,
}

/// Non-cloneable: a send or receive counter belongs to one ordered stream only.
pub struct Records {
    active: Option<Active>,
}

impl Records {
    pub fn new(key: &[u8; 32], app_nonce: &[u8; 16], mac_nonce: &[u8; 16], channel: Channel, local: Side) -> Self {
        let prk = extract(key, app_nonce, mac_nonce);
        let lane = |sender| {
            let info = channel.info(sender);
            let cipher = ChaCha20Poly1305::new((&expand(&prk, &info)).into());
            Lane { cipher, info, sequence: 0 }
        };
        let peer = match local {
            Side::App => Side::Mac,
            Side::Mac => Side::App,
        };
        Self {
            active: Some(Active {
                send: lane(local),
                receive: lane(peer),
            }),
        }
    }

    /// Check the four header bytes before reserving or reading the body. A valid header is not yet authenticated.
    pub fn body_len(&mut self, header: &[u8; 4]) -> Result<usize, RecordError> {
        self.when_open(|_| checked_len(header))
    }

    pub fn seal(&mut self, plaintext: &[u8]) -> Result<Vec<u8>, RecordError> {
        self.when_open(|active| {
            if plaintext.len() > MAX_PLAINTEXT {
                return Err(RecordError);
            }
            let send = &mut active.send;
            let body_len = plaintext.len() + TAG;
            let mut frame = Vec::with_capacity(4 + body_len);
            frame.extend_from_slice(&(body_len as u32).to_be_bytes());
            frame.extend_from_slice(plaintext);
            let tag = send
                .cipher
                .encrypt_in_place_detached(
                    &nonce(send.sequence),
                    &aad(&send.info, send.sequence, body_len as u32),
                    &mut frame[4..],
                )
                .map_err(|_| RecordError)?;
            frame.extend_from_slice(&tag);
            send.sequence = send.sequence.checked_add(1).ok_or(RecordError)?;
            Ok(frame)
        })
    }

    /// Open exactly one complete frame. Consume the counter only after authentication succeeds.
    pub fn open(&mut self, frame: &[u8]) -> Result<Vec<u8>, RecordError> {
        self.when_open(|active| {
            let (header, body) = frame.split_first_chunk::<4>().ok_or(RecordError)?;
            let len = checked_len(header)?;
            if body.len() != len {
                return Err(RecordError);
            }
            let receive = &mut active.receive;
            let content = receive
                .cipher
                .decrypt(
                    &nonce(receive.sequence),
                    Payload {
                        msg: body,
                        aad: &aad(&receive.info, receive.sequence, len as u32),
                    },
                )
                .map_err(|_| RecordError)?;
            receive.sequence = receive.sequence.checked_add(1).ok_or(RecordError)?;
            Ok(content)
        })
    }

    fn when_open<T>(&mut self, work: impl FnOnce(&mut Active) -> Result<T, RecordError>) -> Result<T, RecordError> {
        let active = self.active.as_mut().ok_or(RecordError)?;
        let result = work(active);
        // MAX is reserved: the preceding record can finish, but neither side may use this session again.
        if result.is_err() || active.send.sequence == u64::MAX || active.receive.sequence == u64::MAX {
            self.active = None;
        }
        result
    }
}

fn checked_len(header: &[u8; 4]) -> Result<usize, RecordError> {
    let len = u32::from_be_bytes(*header) as usize;
    if (TAG..=MAX_PLAINTEXT + TAG).contains(&len) {
        Ok(len)
    } else {
        Err(RecordError)
    }
}

// RFC 5869 §§2.2–2.3. Our output is one SHA-256 digest, so expansion needs exactly T(1).
fn extract(key: &[u8; 32], app_nonce: &[u8; 16], mac_nonce: &[u8; 16]) -> [u8; 32] {
    let mut salt = [0; 32];
    salt[..16].copy_from_slice(app_nonce);
    salt[16..].copy_from_slice(mac_nonce);
    let mut hmac = <Hmac<Sha256> as Mac>::new_from_slice(&salt).expect("HMAC accepts every key length");
    hmac.update(key);
    hmac.finalize().into_bytes().into()
}

fn expand(prk: &[u8; 32], info: &[u8]) -> [u8; 32] {
    let mut hmac = <Hmac<Sha256> as Mac>::new_from_slice(prk).expect("HMAC accepts every key length");
    hmac.update(info);
    hmac.update(&[1]);
    hmac.finalize().into_bytes().into()
}

fn nonce(sequence: u64) -> Nonce {
    let mut bytes = [0; 12];
    bytes[4..].copy_from_slice(&sequence.to_be_bytes());
    bytes.into()
}

fn aad(info: &[u8], sequence: u64, body_len: u32) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(info.len() + 1 + 8 + 4);
    bytes.extend_from_slice(info);
    bytes.push(0);
    bytes.extend_from_slice(&sequence.to_be_bytes());
    bytes.extend_from_slice(&body_len.to_be_bytes());
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Deserialize)]
    struct Fixtures {
        version: u8,
        pair_key_hex: String,
        app_nonce_hex: String,
        mac_nonce_hex: String,
        vectors: Vec<Vector>,
    }

    #[derive(Deserialize)]
    struct Vector {
        name: String,
        context: String,
        direction: String,
        sequence: u64,
        plaintext_hex: String,
        key_hex: String,
        nonce_hex: String,
        aad_hex: String,
        ciphertext_tag_hex: String,
        frame_hex: String,
    }

    fn from_hex(text: &str) -> Vec<u8> {
        assert!(text.is_ascii() && text.len().is_multiple_of(2));
        (0..text.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&text[i..i + 2], 16).expect("fixture hex"))
            .collect()
    }

    #[test]
    fn both_ends_match_the_shared_vectors_byte_for_byte() {
        let fixtures: Fixtures =
            serde_json::from_str(include_str!("../../ios/Reflex/Tests/ReflexTests/Resources/secure_records.json")).expect("shared records");
        assert_eq!(fixtures.version, 1);
        assert!(fixtures.vectors.len() >= 6);
        let pair_key = from_hex(&fixtures.pair_key_hex).try_into().expect("32-byte fixture key");
        let app_nonce = from_hex(&fixtures.app_nonce_hex).try_into().expect("16-byte fixture app nonce");
        let mac_nonce = from_hex(&fixtures.mac_nonce_hex).try_into().expect("16-byte fixture Mac nonce");
        // Interleave both directions on each connection. Reading must not advance the writing counter.
        for channel in [Channel::Entered, Channel::Called] {
            let session = |side| Records::new(&pair_key, &app_nonce, &mac_nonce, channel, side);
            let (mut app, mut mac) = (session(Side::App), session(Side::Mac));
            let mut seen = [0; 2];
            for v in fixtures.vectors.iter().filter(|v| v.context == channel.name()) {
                let (writer, reader, index, side) = match v.direction.as_str() {
                    "app-to-mac" => (&mut app, &mut mac, 0, Side::App),
                    "mac-to-app" => (&mut mac, &mut app, 1, Side::Mac),
                    _ => panic!("unknown vector direction"),
                };
                assert_eq!(v.sequence, seen[index], "{}", v.name);
                seen[index] += 1;
                let plain = from_hex(&v.plaintext_hex);
                let info = channel.info(side);
                let prk = extract(&pair_key, &app_nonce, &mac_nonce);
                assert_eq!(expand(&prk, &info).as_slice(), from_hex(&v.key_hex), "{}", v.name);
                assert_eq!(nonce(v.sequence).as_slice(), from_hex(&v.nonce_hex), "{}", v.name);
                let len = (plain.len() + TAG) as u32;
                assert_eq!(aad(&info, v.sequence, len), from_hex(&v.aad_hex), "{}", v.name);
                let frame = writer.seal(&plain).expect("valid record");
                assert_eq!(&frame[4..], from_hex(&v.ciphertext_tag_hex), "{}", v.name);
                let expected = from_hex(&v.frame_hex);
                assert_eq!(frame, expected, "{}", v.name);
                assert_eq!(reader.body_len(expected[..4].try_into().expect("fixture header")), Ok(len as usize));
                assert_eq!(reader.open(&expected), Ok(plain), "{}", v.name);
            }
            assert!(seen.into_iter().all(|count| count > 0));
        }
    }

    fn make(side: Side) -> Records {
        Records::new(&[1; 32], &[2; 16], &[3; 16], Channel::Entered, side)
    }

    fn is_closed(session: &mut Records, frame: &[u8]) {
        assert!(session.seal(b"next").is_err());
        assert!(session.body_len(&16u32.to_be_bytes()).is_err());
        assert!(session.open(frame).is_err());
    }

    #[test]
    fn invalid_input_returns_no_plaintext_and_ends_the_session_in_both_directions() {
        let mut app = make(Side::App);
        let first = app.seal(b"one").expect("first");
        let second = app.seal(b"two").expect("second");
        let mut changed = first.clone();
        *changed.last_mut().expect("tag") ^= 1;
        let mut changed_body = first.clone();
        changed_body[4] ^= 1;
        let mut trailing = first.clone();
        trailing.push(0);
        for bad in [
            &changed[..],
            &changed_body,
            &trailing,
            &first[..2],
            &first[..first.len() - 1],
            &second,
        ] {
            let mut mac = make(Side::Mac);
            assert!(mac.open(bad).is_err());
            is_closed(&mut mac, &first);
        }
        let mut mac = make(Side::Mac);
        assert_eq!(mac.open(&first).as_deref(), Ok(&b"one"[..]));
        assert!(mac.open(&first).is_err());
        is_closed(&mut mac, &second);
    }

    #[test]
    fn another_channel_role_or_handshake_never_opens_the_frame() {
        let frame = make(Side::App).seal(b"one").expect("record");
        for mut receiver in [
            make(Side::App),
            Records::new(&[1; 32], &[2; 16], &[3; 16], Channel::Called, Side::Mac),
            Records::new(&[1; 32], &[4; 16], &[3; 16], Channel::Entered, Side::Mac),
            Records::new(&[1; 32], &[2; 16], &[4; 16], Channel::Entered, Side::Mac),
            Records::new(&[4; 32], &[2; 16], &[3; 16], Channel::Entered, Side::Mac),
        ] {
            assert!(receiver.open(&frame).is_err());
            is_closed(&mut receiver, &frame);
        }
    }

    #[test]
    fn lengths_are_bounded_before_allocating_the_body() {
        let (mut app, mut mac) = (make(Side::App), make(Side::Mac));
        for n in [TAG, MAX_PLAINTEXT + TAG] {
            assert_eq!(mac.body_len(&(n as u32).to_be_bytes()), Ok(n));
        }
        for n in [0, TAG as u32 - 1, (MAX_PLAINTEXT + TAG + 1) as u32, u32::MAX] {
            let mut receiver = make(Side::Mac);
            assert!(receiver.body_len(&n.to_be_bytes()).is_err());
            is_closed(&mut receiver, &[]);
        }
        let mut plain = vec![0x42; MAX_PLAINTEXT];
        let frame = app.seal(&plain).expect("largest permitted plaintext");
        assert!(
            mac.open(&frame).is_ok_and(|opened| opened == plain),
            "largest record must round-trip intact"
        );
        plain.push(0);
        assert!(app.seal(&plain).is_err());
        is_closed(&mut app, &frame);
    }

    #[test]
    fn the_final_permitted_record_closes_both_ends_without_wrapping() {
        let (mut app, mut mac) = (make(Side::App), make(Side::Mac));
        app.active.as_mut().expect("live").send.sequence = u64::MAX - 1;
        mac.active.as_mut().expect("live").receive.sequence = u64::MAX - 1;
        let last = app.seal(b"last").expect("last permitted record");
        assert_eq!(mac.open(&last).as_deref(), Ok(&b"last"[..]));
        is_closed(&mut app, &last);
        is_closed(&mut mac, &last);
    }
}
