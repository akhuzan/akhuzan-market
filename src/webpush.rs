//! Web Push as a sender: the message encryption of RFC 8291 (`aes128gcm`, RFC 8188) and the
//! voluntary application server identification of RFC 8292 (VAPID).
//!
//! A browser subscribes with the server's public key and hands over three things: an
//! endpoint at its push service, its own P-256 public key and a 16-byte secret. A message is
//! encrypted to that key so the push service carries it without reading it, and each request
//! carries a short-lived token signed with the server's key so the push service knows who
//! sends. The server's key is derived from the server secret (`crypto::derive`), so there is
//! nothing to generate or to store.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes128Gcm, Nonce};
use anyhow::{anyhow, bail, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use hkdf::Hkdf;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::elliptic_curve::sec1::ToSec1Point;
use p256::{PublicKey, SecretKey};
use sha2::Sha256;

/// Hosts of the push services browsers subscribe at. A subscription is an address the server
/// will send requests to, so only these are taken: Chrome and Edge on Android (FCM), Firefox,
/// Safari, Edge on Windows.
pub const PUSH_HOSTS: [&str; 5] = [
    "fcm.googleapis.com",
    "updates.push.services.mozilla.com",
    "web.push.apple.com",
    "notify.windows.com",
    "push.services.mozilla.com",
];

/// Longest endpoint taken.
pub const ENDPOINT_MAX: usize = 1024;
/// Seconds a token is good for (RFC 8292 allows at most 24 hours).
const TOKEN_LIFE: i64 = 12 * 3600;
/// Record size written in the header: one record holds the whole message.
const RECORD_SIZE: u32 = 4096;
/// Largest plaintext one record carries: the record less the 16-byte tag and one padding byte.
pub const PLAIN_MAX: usize = 3000;

/// The origin (`scheme://host[:port]`) of an endpoint the server may send to: an https
/// address at one of the push services, or one of `extra` (origins named in the config, for
/// tests).
pub fn endpoint_origin(endpoint: &str, extra: &[String]) -> Option<String> {
    if endpoint.len() > ENDPOINT_MAX || !endpoint.bytes().all(|b| b.is_ascii_graphic()) {
        return None;
    }
    let (scheme, rest) = endpoint.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.is_empty() || authority.contains('@') {
        return None;
    }
    let origin = format!("{scheme}://{authority}");
    if extra.contains(&origin) {
        return Some(origin);
    }
    let host = authority.to_ascii_lowercase();
    let known = PUSH_HOSTS.iter().any(|h| host == *h || host.ends_with(&format!(".{h}")));
    (scheme == "https" && known).then_some(origin)
}

/// The server's signing key.
pub struct Vapid {
    key: SigningKey,
    /// The uncompressed public key, base64url: what a browser subscribes with.
    pub public: String,
}

impl Vapid {
    /// From 32 bytes of key material. A scalar outside the curve's order (about one seed in
    /// 2^32) is hashed on until one fits.
    pub fn from_seed(seed: &[u8; 32]) -> Vapid {
        let mut s = *seed;
        loop {
            if let Ok(sk) = SecretKey::from_slice(&s) {
                let public = B64.encode(sk.public_key().to_sec1_point(false).as_bytes());
                return Vapid {
                    key: SigningKey::from(sk),
                    public,
                };
            }
            s = crate::crypto::sha256(&s);
        }
    }

    /// The `Authorization` header for a request to `origin` (the endpoint's origin), naming
    /// `contact` (a `mailto:` or `https:` address the push service may write to).
    pub fn authorization(&self, origin: &str, contact: &str, now: i64) -> String {
        let header = B64.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
        let claims = B64.encode(serde_json::json!({"aud": origin, "exp": now + TOKEN_LIFE, "sub": contact}).to_string());
        let signing_input = format!("{header}.{claims}");
        let sig: Signature = self.key.sign(signing_input.as_bytes());
        format!("vapid t={signing_input}.{}, k={}", B64.encode(sig.to_bytes()), self.public)
    }
}

/// What a browser hands over when it subscribes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    /// Its uncompressed P-256 public key, 65 bytes.
    pub p256dh: Vec<u8>,
    /// Its authentication secret, 16 bytes.
    pub auth: Vec<u8>,
}

impl Keys {
    /// From the two base64url strings of a `PushSubscription`.
    pub fn parse(p256dh: &str, auth: &str) -> Option<Keys> {
        let p = B64.decode(p256dh.trim_end_matches('=')).ok()?;
        let a = B64.decode(auth.trim_end_matches('=')).ok()?;
        (p.len() == 65 && p[0] == 4 && a.len() == 16 && PublicKey::from_sec1_bytes(&p).is_ok()).then_some(Keys { p256dh: p, auth: a })
    }
}

fn expand<const N: usize>(salt: &[u8], ikm: &[u8], info: &[u8]) -> Result<[u8; N]> {
    let mut out = [0u8; N];
    Hkdf::<Sha256>::new(Some(salt), ikm)
        .expand(info, &mut out)
        .map_err(|_| anyhow!("key derivation failed"))?;
    Ok(out)
}

/// The body of a push request: `plain` encrypted to the subscription with a one-time key
/// pair and salt (RFC 8291 §3.4, in one `aes128gcm` record).
pub fn encrypt_with(keys: &Keys, plain: &[u8], ephemeral: &SecretKey, salt: &[u8; 16]) -> Result<Vec<u8>> {
    if plain.len() > PLAIN_MAX {
        bail!("a push message is at most {PLAIN_MAX} bytes");
    }
    let ua = PublicKey::from_sec1_bytes(&keys.p256dh).map_err(|_| anyhow!("the subscription's key is not a P-256 point"))?;
    let as_public = ephemeral.public_key().to_sec1_point(false);
    let shared = p256::ecdh::diffie_hellman(ephemeral.to_nonzero_scalar(), ua.as_affine());
    let mut info = b"WebPush: info\0".to_vec();
    info.extend_from_slice(&keys.p256dh);
    info.extend_from_slice(as_public.as_bytes());
    let ikm: [u8; 32] = expand(&keys.auth, shared.raw_secret_bytes(), &info)?;
    let cek: [u8; 16] = expand(salt, &ikm, b"Content-Encoding: aes128gcm\0")?;
    let nonce: [u8; 12] = expand(salt, &ikm, b"Content-Encoding: nonce\0")?;
    // The last (here the only) record ends with the delimiter 0x02.
    let mut record = plain.to_vec();
    record.push(2);
    let sealed = Aes128Gcm::new(&cek.into())
        .encrypt(Nonce::from_slice(&nonce), record.as_slice())
        .map_err(|_| anyhow!("encryption failed"))?;
    let mut out = Vec::with_capacity(16 + 4 + 1 + 65 + sealed.len());
    out.extend_from_slice(salt);
    out.extend_from_slice(&RECORD_SIZE.to_be_bytes());
    out.push(as_public.as_bytes().len() as u8);
    out.extend_from_slice(as_public.as_bytes());
    out.extend_from_slice(&sealed);
    Ok(out)
}

/// `encrypt_with` under a fresh key pair and salt.
pub fn encrypt(keys: &Keys, plain: &[u8]) -> Result<Vec<u8>> {
    let salt: [u8; 16] = crate::crypto::random()?;
    loop {
        let seed: [u8; 32] = crate::crypto::random()?;
        if let Ok(sk) = SecretKey::from_slice(&seed) {
            return encrypt_with(keys, plain, &sk, &salt);
        }
    }
}

/// What the subscriber's side does with a body: for tests and for checking a mock push
/// service against. `private` is the subscription's own key.
pub fn decrypt(body: &[u8], private: &SecretKey, auth: &[u8]) -> Result<Vec<u8>> {
    if body.len() < 16 + 4 + 1 + 65 + 17 || body[20] != 65 {
        bail!("not a one-record aes128gcm body");
    }
    let (salt, as_public, sealed) = (&body[..16], &body[21..86], &body[86..]);
    let sender = PublicKey::from_sec1_bytes(as_public).map_err(|_| anyhow!("the sender's key is not a P-256 point"))?;
    let shared = p256::ecdh::diffie_hellman(private.to_nonzero_scalar(), sender.as_affine());
    let mut info = b"WebPush: info\0".to_vec();
    info.extend_from_slice(private.public_key().to_sec1_point(false).as_bytes());
    info.extend_from_slice(as_public);
    let ikm: [u8; 32] = expand(auth, shared.raw_secret_bytes(), &info)?;
    let cek: [u8; 16] = expand(salt, &ikm, b"Content-Encoding: aes128gcm\0")?;
    let nonce: [u8; 12] = expand(salt, &ikm, b"Content-Encoding: nonce\0")?;
    let mut plain = Aes128Gcm::new(&cek.into())
        .decrypt(Nonce::from_slice(&nonce), sealed)
        .map_err(|_| anyhow!("the body does not open with this key"))?;
    while plain.last() == Some(&0) {
        plain.pop();
    }
    if plain.pop() != Some(2) {
        bail!("the record has no end delimiter");
    }
    Ok(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::signature::Verifier;
    use p256::ecdsa::VerifyingKey;

    fn b64(s: &str) -> Vec<u8> {
        B64.decode(s).unwrap()
    }

    /// RFC 8291, Appendix A.
    #[test]
    fn the_rfc_8291_example() {
        let plain = b"When I grow up, I want to be a watermelon";
        let as_private = SecretKey::from_slice(&b64("yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw")).unwrap();
        let ua_private = SecretKey::from_slice(&b64("q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94")).unwrap();
        let ua_public = "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
        assert_eq!(B64.encode(ua_private.public_key().to_sec1_point(false).as_bytes()), ua_public);
        assert_eq!(
            B64.encode(as_private.public_key().to_sec1_point(false).as_bytes()),
            "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8"
        );
        let keys = Keys::parse(ua_public, "BTBZMqHH6r4Tts7J_aSIgg").unwrap();
        let salt: [u8; 16] = b64("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap();
        let body = encrypt_with(&keys, plain, &as_private, &salt).unwrap();
        assert_eq!(
            B64.encode(&body),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
        assert_eq!(decrypt(&body, &ua_private, &keys.auth).unwrap(), plain);
    }

    #[test]
    fn a_fresh_message_opens_only_with_the_subscription() {
        let ua = SecretKey::from_slice(&[7u8; 32]).unwrap();
        let keys = Keys {
            p256dh: ua.public_key().to_sec1_point(false).as_bytes().to_vec(),
            auth: vec![9u8; 16],
        };
        let body = encrypt(&keys, "新消息".as_bytes()).unwrap();
        assert_eq!(decrypt(&body, &ua, &keys.auth).unwrap(), "新消息".as_bytes());
        assert_ne!(encrypt(&keys, b"x").unwrap(), encrypt(&keys, b"x").unwrap(), "a fresh key and salt each time");
        assert!(decrypt(&body, &SecretKey::from_slice(&[8u8; 32]).unwrap(), &keys.auth).is_err());
        assert!(decrypt(&body, &ua, &[1u8; 16]).is_err());
        assert!(encrypt(&keys, &vec![0u8; PLAIN_MAX + 1]).is_err());
        assert!(Keys::parse("AAAA", "BTBZMqHH6r4Tts7J_aSIgg").is_none());
        assert!(Keys::parse(&B64.encode([4u8; 65]), "BTBZMqHH6r4Tts7J_aSIgg").is_none(), "not on the curve");
    }

    #[test]
    fn the_token_is_signed_by_the_published_key() {
        let v = Vapid::from_seed(&[3u8; 32]);
        assert_eq!(Vapid::from_seed(&[3u8; 32]).public, v.public);
        let h = v.authorization("https://fcm.googleapis.com", "mailto:ops@example.org", 1_800_000_000);
        let rest = h.strip_prefix("vapid t=").unwrap();
        let (token, key) = rest.split_once(", k=").unwrap();
        assert_eq!(key, v.public);
        let parts: Vec<&str> = token.split('.').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(b64(parts[0]), br#"{"typ":"JWT","alg":"ES256"}"#);
        let claims: serde_json::Value = serde_json::from_slice(&b64(parts[1])).unwrap();
        assert_eq!(
            claims,
            serde_json::json!({"aud": "https://fcm.googleapis.com", "exp": 1_800_000_000i64 + TOKEN_LIFE, "sub": "mailto:ops@example.org"})
        );
        let vk = VerifyingKey::from_sec1_bytes(&b64(key)).unwrap();
        let sig = Signature::from_slice(&b64(parts[2])).unwrap();
        assert!(vk.verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &sig).is_ok());
    }

    #[test]
    fn only_push_services_are_sent_to() {
        let none: [String; 0] = [];
        for ok in [
            "https://fcm.googleapis.com/fcm/send/abc:def",
            "https://updates.push.services.mozilla.com/wpush/v2/gAAA",
            "https://web.push.apple.com/QGd",
            "https://db5p.notify.windows.com/w/?token=x",
        ] {
            assert!(endpoint_origin(ok, &none).is_some(), "{ok}");
        }
        for bad in [
            "http://fcm.googleapis.com/fcm/send/x",
            "https://fcm.googleapis.com.evil.example/x",
            "https://evilfcm.googleapis.com.example/x",
            "https://user@fcm.googleapis.com/x",
            "https://127.0.0.1/x",
            "https://169.254.169.254/latest/meta-data",
            "file:///etc/passwd",
            "https://fcm.googleapis.com/a b",
            "",
        ] {
            assert!(endpoint_origin(bad, &none).is_none(), "{bad}");
        }
        let extra = ["http://127.0.0.1:9911".to_string()];
        assert_eq!(
            endpoint_origin("http://127.0.0.1:9911/push/1", &extra).as_deref(),
            Some("http://127.0.0.1:9911")
        );
        assert!(endpoint_origin("http://127.0.0.1:9912/push/1", &extra).is_none());
        assert!(endpoint_origin(&format!("https://fcm.googleapis.com/{}", "a".repeat(ENDPOINT_MAX)), &none).is_none());
    }
}
