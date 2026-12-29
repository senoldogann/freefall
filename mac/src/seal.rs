//! Locks what Freefall writes to this Mac's disk. Every program of the same user can read our folder; without the key,
//! which the Keychain gives to nobody else, it learns nothing from it, and neither does a backup.
//!
//! A sealed file is a line that says so, a number used once, and the content under XChaCha20-Poly1305. The number is
//! long enough to be drawn by chance for every writing.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::core::along::Ink;

const MARK: &[u8] = b"freefall sealed 1\n";
const NONCE: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("it is damaged, or was sealed with another key")]
pub struct Broken;

#[derive(Clone)]
pub struct Seal {
    lock: XChaCha20Poly1305,
    ink: Ink,
}

impl Seal {
    pub fn new(key: &[u8; 32]) -> Self {
        let mut code = <Hmac<Sha256> as Mac>::new_from_slice(key).expect("any length will do");
        code.update(b"freefall/prints");
        Self { lock: XChaCha20Poly1305::new(key.into()), ink: Ink::new(code.finalize().into_bytes().into()) }
    }

    /// For prints that only whoever has the key can compare with anything.
    pub fn ink(&self) -> &Ink {
        &self.ink
    }

    /// `name` is part of the lock, so that no file can be put in the place of another.
    pub fn close(&self, name: &str, content: &[u8]) -> Result<Vec<u8>, Broken> {
        let nonce: [u8; NONCE] = rand::random();
        let locked = self.lock.encrypt(&XNonce::from(nonce), Payload { msg: content, aad: name.as_bytes() }).map_err(|_| Broken)?;
        Ok([MARK, &nonce, &locked].concat())
    }

    pub fn open(&self, name: &str, sealed: &[u8]) -> Result<Vec<u8>, Broken> {
        let (nonce, locked) = sealed.strip_prefix(MARK).and_then(|rest| rest.split_first_chunk::<NONCE>()).ok_or(Broken)?;
        self.lock.decrypt(&XNonce::from(*nonce), Payload { msg: locked, aad: name.as_bytes() }).map_err(|_| Broken)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_key_opens_it_and_only_under_its_name() {
        let seal = Seal::new(&[7; 32]);
        let text = "Annem dediğin kişi Fatma Hanım.".as_bytes();
        let sealed = seal.close("facts", text).unwrap_or_default();
        assert_eq!(seal.open("facts", &sealed).as_deref(), Ok(text));
        assert!(!sealed.windows(5).any(|part| part == b"Fatma"));
        assert_eq!(seal.open("habits", &sealed), Err(Broken));
        assert_eq!(Seal::new(&[8; 32]).open("facts", &sealed), Err(Broken));
        // the same content looks different every time
        assert_ne!(seal.close("facts", text).unwrap_or_default(), sealed);
    }

    #[test]
    fn whatever_was_changed_or_cut_off_is_noticed() {
        let seal = Seal::new(&[7; 32]);
        let sealed = seal.close("facts", b"[]").unwrap_or_default();
        for at in [0, MARK.len(), MARK.len() + NONCE, sealed.len() - 1] {
            let mut other = sealed.clone();
            other[at] ^= 1;
            assert_eq!(seal.open("facts", &other), Err(Broken), "byte {at}");
        }
        assert_eq!(seal.open("facts", &sealed[..MARK.len() + 3]), Err(Broken));
        assert_eq!(seal.open("facts", b"[]"), Err(Broken));
    }
}
