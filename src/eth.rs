//! Ethereum addresses and EIP-191 personal_sign recovery.

use k256::ecdsa::{RecoveryId, Signature, VerifyingKey};
use tiny_keccak::{Hasher, Keccak};

use crate::crypto::{hex_decode, hex_encode};

pub fn keccak256(b: &[u8]) -> [u8; 32] {
    let mut k = Keccak::v256();
    k.update(b);
    let mut out = [0u8; 32];
    k.finalize(&mut out);
    out
}

/// `0x` plus 40 hex digits in any case -> the lowercase form used everywhere in the market.
pub fn parse_address(s: &str) -> Option<String> {
    let h = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X"))?;
    if h.len() != 40 || !h.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("0x{}", h.to_ascii_lowercase()))
}

/// Raw bytes of an address already in lowercase form.
pub fn address_bytes(a: &str) -> Option<[u8; 20]> {
    hex_decode(a.strip_prefix("0x")?)?.try_into().ok()
}

/// EIP-55 mixed-case checksum form of a lowercase address.
pub fn checksum(a: &str) -> String {
    let h = a.trim_start_matches("0x");
    let hash = keccak256(h.as_bytes());
    let mut out = String::from("0x");
    for (i, c) in h.chars().enumerate() {
        let nib = (hash[i / 2] >> if i % 2 == 0 { 4 } else { 0 }) & 15;
        out.push(if c.is_ascii_alphabetic() && nib >= 8 { c.to_ascii_uppercase() } else { c });
    }
    out
}

#[derive(Debug, PartialEq, Eq)]
pub enum SigError {
    /// Not 65 bytes of hex, v outside {0, 1, 27, 28}, r or s out of range, or high s.
    Malformed,
    /// Well formed, but no public key recovers from it.
    Unrecoverable,
}

/// The EIP-191 digest that personal_sign signs.
pub fn personal_digest(message: &str) -> [u8; 32] {
    let mut b = format!("\x19Ethereum Signed Message:\n{}", message.len()).into_bytes();
    b.extend_from_slice(message.as_bytes());
    keccak256(&b)
}

/// A signature checked for shape: 65 bytes, v in {0, 1, 27, 28}, r and s in range, low s.
pub struct ParsedSignature {
    sig: Signature,
    rid: RecoveryId,
}

pub fn parse_signature(signature: &str) -> Result<ParsedSignature, SigError> {
    let h = signature.strip_prefix("0x").unwrap_or(signature);
    let raw = hex_decode(h).ok_or(SigError::Malformed)?;
    if raw.len() != 65 {
        return Err(SigError::Malformed);
    }
    let v = match raw[64] {
        0 | 27 => 0,
        1 | 28 => 1,
        _ => return Err(SigError::Malformed),
    };
    let sig = Signature::from_slice(&raw[..64]).map_err(|_| SigError::Malformed)?;
    // Each signature has a twin with s negated; only the low-s form is accepted (EIP-2).
    if sig.normalize_s() != sig {
        return Err(SigError::Malformed);
    }
    let rid = RecoveryId::from_byte(v).ok_or(SigError::Malformed)?;
    Ok(ParsedSignature { sig, rid })
}

/// The lowercase address that signed `message` with personal_sign.
pub fn recover_personal(message: &str, sig: &ParsedSignature) -> Result<String, SigError> {
    recover_digest(&personal_digest(message), sig)
}

/// The lowercase address that signed this digest.
pub fn recover_digest(digest: &[u8; 32], sig: &ParsedSignature) -> Result<String, SigError> {
    let key = VerifyingKey::recover_from_prehash(digest, &sig.sig, sig.rid).map_err(|_| SigError::Unrecoverable)?;
    Ok(key_address(&key))
}

pub fn key_address(key: &VerifyingKey) -> String {
    let point = key.to_sec1_point(false);
    let hash = keccak256(&point.as_bytes()[1..]);
    format!("0x{}", hex_encode(&hash[12..]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use k256::ecdsa::SigningKey;

    #[test]
    fn eip55_vectors() {
        for a in [
            "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed",
            "0xfB6916095ca1df60bB79Ce92cE3Ea74c37c5d359",
            "0xdbF03B407c01E7cD3CBea99509d93f8DDDC8C6FB",
            "0xD1220A0cf47c7B9Be7A2E6BA89F429762e7b9aDb",
        ] {
            assert_eq!(checksum(&parse_address(a).unwrap()), a);
        }
    }

    #[test]
    fn parse() {
        assert_eq!(
            parse_address("0xABCDEF0123456789abcdef0123456789ABCDEF01").as_deref(),
            Some("0xabcdef0123456789abcdef0123456789abcdef01")
        );
        assert!(parse_address("abcdef0123456789abcdef0123456789abcdef01").is_none());
        assert!(parse_address("0xabcdef0123456789abcdef0123456789abcdef0").is_none());
        assert!(parse_address("0xabcdef0123456789abcdef0123456789abcdefgg").is_none());
    }

    fn sign(key: &SigningKey, msg: &str) -> Vec<u8> {
        let (sig, rid) = key.sign_prehash_recoverable(&personal_digest(msg));
        let mut out = sig.to_bytes().to_vec();
        out.push(27 + rid.to_byte());
        out
    }

    fn recover(message: &str, signature: &str) -> Result<String, SigError> {
        recover_personal(message, &parse_signature(signature)?)
    }

    #[test]
    fn recovers_and_rejects() {
        let key = SigningKey::from_slice(&[0x42u8; 32]).unwrap();
        let me = key_address(key.verifying_key());
        let raw = sign(&key, "hello");
        assert_eq!(recover("hello", &format!("0x{}", hex_encode(&raw))).unwrap(), me);
        let mut v01 = raw.clone();
        v01[64] -= 27;
        assert_eq!(recover("hello", &hex_encode(&v01)).unwrap(), me);
        assert_ne!(recover("hullo", &hex_encode(&raw)).unwrap(), me);
        let mut badv = raw.clone();
        badv[64] = 29;
        assert_eq!(recover("hello", &hex_encode(&badv)), Err(SigError::Malformed));
        assert_eq!(recover("hello", &hex_encode(&raw[..64])), Err(SigError::Malformed));
        assert_eq!(recover("hello", "0xzz"), Err(SigError::Malformed));
        // High-s twin of a valid signature: same signer mathematically, refused.
        let sig = Signature::from_slice(&raw[..64]).unwrap();
        let (r, s) = sig.split_scalars();
        let high = Signature::from_scalars(r, -*s).unwrap();
        let mut hb = high.to_bytes().to_vec();
        hb.push(raw[64] ^ 1);
        assert_eq!(recover("hello", &hex_encode(&hb)), Err(SigError::Malformed));
    }
}
