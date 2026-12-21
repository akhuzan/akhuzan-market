//! Hashing, randomness, key derivation and message encryption.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{anyhow, Result};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};

/// HKDF info for the message key. A new key purpose takes a new info string.
pub const INFO_MESSAGES: &str = "akhuzan.market messages v1";
/// HKDF info for the key that seals accounts' records.
pub const INFO_RECORDS: &str = "akhuzan.market records v1";

pub fn hex_encode(b: &[u8]) -> String {
    const D: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(b.len() * 2);
    for x in b {
        s.push(D[(x >> 4) as usize] as char);
        s.push(D[(x & 15) as usize] as char);
    }
    s
}

pub fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    let nib = |c: u8| match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    };
    s.as_bytes().chunks(2).map(|p| Some(nib(p[0])? << 4 | nib(p[1])?)).collect()
}

pub fn sha256(b: &[u8]) -> [u8; 32] {
    Sha256::digest(b).into()
}

/// Whether two secrets are equal, in time that does not depend on where they differ (or on
/// their lengths: both are hashed first).
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    let (x, y) = (sha256(a), sha256(b));
    let diff = x.iter().zip(y.iter()).fold(0u8, |acc, (p, q)| acc | (p ^ q));
    std::hint::black_box(diff) == 0
}

pub fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).map_err(|e| anyhow!("system randomness unavailable: {e}"))?;
    Ok(b)
}

/// A 32-byte key for one purpose, derived from the server secret.
pub fn derive(secret: &[u8; 32], info: &str) -> [u8; 32] {
    let mut out = [0u8; 32];
    // 32 bytes is far below HKDF-SHA256's output limit, so expand cannot fail.
    let _ = Hkdf::<Sha256>::new(None, secret).expand(info.as_bytes(), &mut out);
    out
}

/// AES-256-GCM for consultation messages. The associated data binds each ciphertext to
/// its conversation, sender and time, so rows cannot be swapped between threads or senders.
pub struct MessageCipher {
    aead: Aes256Gcm,
}

/// One sealed message: the random nonce and the ciphertext with its tag.
pub struct Sealed {
    pub nonce: [u8; 12],
    pub body: Vec<u8>,
}

fn aad(conversation: i64, sender: &[u8; 20], at: i64) -> Vec<u8> {
    let mut a = Vec::with_capacity(36);
    a.extend_from_slice(&conversation.to_be_bytes());
    a.extend_from_slice(sender);
    a.extend_from_slice(&at.to_be_bytes());
    a
}

impl MessageCipher {
    pub fn new(secret: &[u8; 32]) -> MessageCipher {
        let key = derive(secret, INFO_MESSAGES);
        MessageCipher {
            aead: Aes256Gcm::new(&key.into()),
        }
    }

    pub fn seal(&self, conversation: i64, sender: &[u8; 20], at: i64, text: &str) -> Result<Sealed> {
        let nonce = random::<12>()?;
        let body = self
            .aead
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: text.as_bytes(),
                    aad: &aad(conversation, sender, at),
                },
            )
            .map_err(|_| anyhow!("message encryption failed"))?;
        Ok(Sealed { nonce, body })
    }

    pub fn open(&self, conversation: i64, sender: &[u8; 20], at: i64, nonce: &[u8], body: &[u8]) -> Result<String> {
        if nonce.len() != 12 {
            return Err(anyhow!("message {conversation}: stored nonce has the wrong length"));
        }
        let plain = self
            .aead
            .decrypt(
                Nonce::from_slice(nonce),
                Payload {
                    msg: body,
                    aad: &aad(conversation, sender, at),
                },
            )
            .map_err(|_| anyhow!("a message in conversation {conversation} does not decrypt with the current secret"))?;
        String::from_utf8(plain).map_err(|_| anyhow!("a message in conversation {conversation} is not UTF-8"))
    }
}

/// AES-256-GCM for an account's records (`records`). The associated data is the account's
/// address, so one account's row does not open as another's.
pub struct RecordCipher {
    aead: Aes256Gcm,
}

impl RecordCipher {
    pub fn new(secret: &[u8; 32]) -> RecordCipher {
        RecordCipher {
            aead: Aes256Gcm::new(&derive(secret, INFO_RECORDS).into()),
        }
    }

    pub fn seal(&self, account: &str, plain: &[u8]) -> Result<Sealed> {
        let nonce = random::<12>()?;
        let body = self
            .aead
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: plain,
                    aad: account.as_bytes(),
                },
            )
            .map_err(|_| anyhow!("record encryption failed"))?;
        Ok(Sealed { nonce, body })
    }

    pub fn open(&self, account: &str, nonce: &[u8], body: &[u8]) -> Result<Vec<u8>> {
        if nonce.len() != 12 {
            return Err(anyhow!("records of {account}: stored nonce has the wrong length"));
        }
        self.aead
            .decrypt(
                Nonce::from_slice(nonce),
                Payload {
                    msg: body,
                    aad: account.as_bytes(),
                },
            )
            .map_err(|_| anyhow!("records of {account} do not decrypt with the current secret"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_open_only_as_their_account() {
        let c = RecordCipher::new(&[7u8; 32]);
        let s = c.seal("0xaa", b"{}").unwrap();
        assert_eq!(c.open("0xaa", &s.nonce, &s.body).unwrap(), b"{}");
        assert!(c.open("0xbb", &s.nonce, &s.body).is_err());
        assert!(RecordCipher::new(&[8u8; 32]).open("0xaa", &s.nonce, &s.body).is_err());
        assert!(!s.body.windows(2).any(|w| w == b"{}"));
    }

    #[test]
    fn hex_round_trip() {
        assert_eq!(hex_encode(&[0, 0xab, 0xff]), "00abff");
        assert_eq!(hex_decode("00ABff"), Some(vec![0, 0xab, 0xff]));
        assert_eq!(hex_decode("0g"), None);
        assert_eq!(hex_decode("abc"), None);
    }

    #[test]
    fn constant_time_equality() {
        assert!(ct_eq(b"token-0123456789", b"token-0123456789"));
        assert!(!ct_eq(b"token-0123456789", b"token-0123456788"));
        assert!(!ct_eq(b"token", b"token-0123456789"));
        assert!(!ct_eq(b"", b"x"));
    }

    #[test]
    fn derive_separates_purposes() {
        let s = [7u8; 32];
        assert_ne!(derive(&s, INFO_MESSAGES), derive(&s, "other"));
        assert_eq!(derive(&s, INFO_MESSAGES), derive(&s, INFO_MESSAGES));
    }

    #[test]
    fn seal_binds_context() {
        let c = MessageCipher::new(&[1u8; 32]);
        let who = [9u8; 20];
        let s = c.seal(5, &who, 100, "你好").unwrap();
        assert_eq!(c.open(5, &who, 100, &s.nonce, &s.body).unwrap(), "你好");
        assert!(c.open(6, &who, 100, &s.nonce, &s.body).is_err());
        assert!(c.open(5, &[8u8; 20], 100, &s.nonce, &s.body).is_err());
        assert!(c.open(5, &who, 101, &s.nonce, &s.body).is_err());
        assert!(MessageCipher::new(&[2u8; 32]).open(5, &who, 100, &s.nonce, &s.body).is_err());
    }
}
