//! Per-visitor request limits for the public listener, in memory only.
//!
//! A visitor is the TCP peer's address, or, when the peer is loopback (a tunnel or reverse
//! proxy on this host) and `client_ip_header` is configured, the address that header names.
//! IPv6 addresses count by their /64, the block one subscriber is usually given. Addresses
//! live only in this table, keyed with the request class, and leave it once their bucket is
//! full again; they are never written to the database or to a log.

use axum::http::{HeaderMap, Method};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::Mutex;
use std::time::Instant;

/// What a request costs against, each with its own bucket per visitor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Class {
    /// POST /api/auth/challenge, /api/auth/login, /api/auth/eravon… and /api/auth/vault/…
    SignIn,
    /// POST /api/images and PUT /api/me/avatar: both decode and re-encode a picture.
    Image,
    /// POST /api/receipts…: handing one in reads the chain.
    Receipt,
    /// POST /api/support/ask: each is an answer the site pays for.
    Ask,
    /// POST /mcp and the token exchange: many people's AI apps come from their makers' few addresses.
    Agent,
    /// One account's calls at /mcp, whatever address they come from (`account_key`).
    Tool,
    /// Any other POST, PUT or DELETE.
    Write,
    /// Everything else.
    Read,
}

/// An account's own place in the table: a private IPv6 block made of its address, so that it can
/// meet no visitor's.
pub fn account_key(account: &str) -> IpAddr {
    let h = crate::crypto::sha256(account.as_bytes());
    let mut b = [0u8; 16];
    b[..8].copy_from_slice(&h[..8]);
    b[0] = 0xfd;
    IpAddr::V6(Ipv6Addr::from(b))
}

impl Class {
    /// Requests a visitor may make in a minute; also the burst allowed at once.
    pub const fn per_minute(self) -> u32 {
        match self {
            Class::SignIn => 20,
            Class::Image => 60,
            Class::Receipt => 30,
            Class::Ask => 12,
            Class::Agent => 6000,
            Class::Tool => 240,
            Class::Write => 120,
            Class::Read => 1200,
        }
    }

    pub fn of(method: &Method, path: &str) -> Class {
        let write = matches!(*method, Method::POST | Method::PUT | Method::DELETE | Method::PATCH);
        if !write {
            Class::Read
        } else if path == "/api/auth/challenge"
            || path == "/api/auth/login"
            || path == "/api/auth/eravon"
            || path == "/api/auth/wallet"
            || path == "/api/proofs/phone"
            || path.starts_with("/api/auth/eravon/")
            || path.starts_with("/api/auth/vault/")
        {
            Class::SignIn
        } else if path == "/api/images"
            || path.starts_with("/api/me/pictures")
            || path.starts_with("/api/pictures/")
            || path == "/api/shots"
            || path == "/api/me/avatar"
        {
            Class::Image
        } else if path.starts_with("/api/receipts") {
            Class::Receipt
        } else if path == "/mcp" || path == "/oauth/token" {
            Class::Agent
        } else if path == "/api/support/ask" {
            Class::Ask
        } else {
            Class::Write
        }
    }
}

/// Most visitor buckets held at once. Past it, idle buckets go first, then the least
/// recently used, so memory stays bounded whatever the number of addresses.
pub const MAX_BUCKETS: usize = 100_000;

struct Bucket {
    tokens: f64,
    at: Instant,
}

pub struct Limiter {
    buckets: Mutex<HashMap<(Class, IpAddr), Bucket>>,
    /// Bytes each address has been charged since its day began.
    bytes: Mutex<HashMap<IpAddr, (Instant, u64)>>,
    max: usize,
}

/// The address a request is counted under, put on the request by the limiting layer.
#[derive(Clone, Copy, Debug)]
pub struct ClientIp(pub IpAddr);

const DAY: std::time::Duration = std::time::Duration::from_secs(86_400);

impl Default for Limiter {
    fn default() -> Limiter {
        Limiter::with_capacity(MAX_BUCKETS)
    }
}

impl Limiter {
    pub fn with_capacity(max: usize) -> Limiter {
        Limiter {
            buckets: Mutex::new(HashMap::new()),
            bytes: Mutex::new(HashMap::new()),
            max: max.max(1),
        }
    }

    /// Take one token. `Err(seconds)`: none left; one is back after that many seconds.
    pub fn take(&self, class: Class, ip: IpAddr, now: Instant) -> Result<(), u64> {
        let cap = class.per_minute() as f64;
        let rate = cap / 60.0;
        let mut map = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        if !map.contains_key(&(class, ip)) && map.len() >= self.max {
            evict(&mut map, now, self.max);
        }
        let b = map.entry((class, ip)).or_insert(Bucket { tokens: cap, at: now });
        let elapsed = now.saturating_duration_since(b.at).as_secs_f64();
        b.tokens = (b.tokens + elapsed * rate).min(cap);
        b.at = now;
        if b.tokens >= 1.0 {
            b.tokens -= 1.0;
            Ok(())
        } else {
            Err((((1.0 - b.tokens) / rate).ceil() as u64).max(1))
        }
    }

    /// Count `n` bytes against the address's day. False, and nothing counted, when that
    /// would pass `cap`. A full table refuses addresses it has no entry for: the day's
    /// entries cannot be dropped early without handing their allowance back.
    pub fn charge(&self, ip: IpAddr, n: u64, cap: u64, now: Instant) -> bool {
        let mut map = self.bytes.lock().unwrap_or_else(|e| e.into_inner());
        if !map.contains_key(&ip) && map.len() >= self.max {
            map.retain(|_, (at, _)| now.saturating_duration_since(*at) < DAY);
            if map.len() >= self.max {
                return false;
            }
        }
        let e = map.entry(ip).or_insert((now, 0));
        if now.saturating_duration_since(e.0) >= DAY {
            *e = (now, 0);
        }
        if e.1.saturating_add(n) > cap {
            return false;
        }
        e.1 += n;
        true
    }

    /// Drop buckets that have filled up again: they hold nothing a fresh one would not.
    pub fn sweep(&self, now: Instant) {
        let mut map = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|(class, _), b| !idle(*class, b, now));
        drop(map);
        let mut bytes = self.bytes.lock().unwrap_or_else(|e| e.into_inner());
        bytes.retain(|_, (at, _)| now.saturating_duration_since(*at) < DAY);
    }

    pub fn len(&self) -> usize {
        self.buckets.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

fn idle(class: Class, b: &Bucket, now: Instant) -> bool {
    let cap = class.per_minute() as f64;
    b.tokens + now.saturating_duration_since(b.at).as_secs_f64() * cap / 60.0 >= cap
}

/// Make room: idle buckets first; if that is not enough, the least recently used down to
/// three quarters of the limit.
fn evict(map: &mut HashMap<(Class, IpAddr), Bucket>, now: Instant, max: usize) {
    map.retain(|(class, _), b| !idle(*class, b, now));
    if map.len() < max {
        return;
    }
    let keep = max * 3 / 4;
    let mut ages: Vec<((Class, IpAddr), Instant)> = map.iter().map(|(k, b)| (*k, b.at)).collect();
    ages.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
    for (k, _) in ages.into_iter().skip(keep) {
        map.remove(&k);
    }
}

/// The address a request is counted under.
pub fn client_ip(peer: SocketAddr, headers: &HeaderMap, header: &str) -> IpAddr {
    let peer_ip = canonical(peer.ip());
    if peer_ip.is_loopback() && !header.is_empty() {
        let named = headers
            .get(header)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
            .and_then(|v| v.trim().parse::<IpAddr>().ok());
        if let Some(ip) = named {
            return group(canonical(ip));
        }
    }
    group(peer_ip)
}

/// An IPv4 address written as IPv6 is the IPv4 address.
fn canonical(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map(IpAddr::V4).unwrap_or(IpAddr::V6(v6)),
        v4 => v4,
    }
}

/// IPv6 addresses count by their /64.
fn group(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => {
            let s = v6.segments();
            IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
        v4 => v4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;
    use std::time::Duration;

    fn ip(s: &str) -> IpAddr {
        s.parse().unwrap()
    }

    #[test]
    fn buckets_refill() {
        let l = Limiter::default();
        let t0 = Instant::now();
        let a = ip("203.0.113.7");
        for _ in 0..20 {
            assert!(l.take(Class::SignIn, a, t0).is_ok());
        }
        let wait = l.take(Class::SignIn, a, t0).unwrap_err();
        assert_eq!(wait, 3, "one token every three seconds");
        assert!(l.take(Class::SignIn, ip("203.0.113.8"), t0).is_ok(), "another visitor has its own bucket");
        assert!(l.take(Class::Read, a, t0).is_ok(), "another class has its own bucket");
        assert!(l.take(Class::SignIn, a, t0 + Duration::from_secs(3)).is_ok());
        assert!(l.take(Class::SignIn, a, t0 + Duration::from_secs(3)).is_err());
        l.sweep(t0 + Duration::from_secs(70));
        assert!(l.is_empty(), "full buckets are forgotten");
    }

    #[test]
    fn daily_bytes() {
        let l = Limiter::with_capacity(2);
        let t0 = Instant::now();
        let ip = |n: u8| IpAddr::from([203, 0, 113, n]);
        assert!(l.charge(ip(1), 600, 1000, t0));
        assert!(!l.charge(ip(1), 500, 1000, t0), "over the day's allowance");
        assert!(l.charge(ip(1), 400, 1000, t0), "a refused charge counted nothing");
        assert!(l.charge(ip(2), 1000, 1000, t0));
        assert!(!l.charge(ip(3), 1, 1000, t0), "a full table takes no new address within the day");
        let next = t0 + DAY;
        assert!(l.charge(ip(3), 1, 1000, next), "day-old entries make room");
        assert!(l.charge(ip(1), 1000, 1000, next), "a new day, a new allowance");
        l.sweep(next + DAY);
        assert!(l.bytes.lock().unwrap().is_empty());
    }

    #[test]
    fn memory_is_bounded() {
        let l = Limiter::with_capacity(100);
        let t0 = Instant::now();
        for i in 0..1000u32 {
            let a = IpAddr::from(i.to_be_bytes());
            let _ = l.take(Class::Write, a, t0 + Duration::from_millis(i as u64));
            assert!(l.len() <= 100);
        }
    }

    #[test]
    fn classes() {
        assert_eq!(Class::of(&Method::POST, "/api/auth/login"), Class::SignIn);
        assert_eq!(Class::of(&Method::POST, "/api/auth/challenge"), Class::SignIn);
        assert_eq!(Class::of(&Method::POST, "/api/auth/vault/open"), Class::SignIn);
        assert_eq!(Class::of(&Method::POST, "/api/auth/eravon"), Class::SignIn);
        assert_eq!(Class::of(&Method::POST, "/api/auth/eravon/link"), Class::SignIn);
        assert_eq!(Class::of(&Method::POST, "/api/images"), Class::Image);
        assert_eq!(Class::of(&Method::PUT, "/api/me/avatar"), Class::Image);
        assert_eq!(Class::of(&Method::DELETE, "/api/me/avatar"), Class::Image);
        assert_eq!(Class::of(&Method::DELETE, "/api/me"), Class::Write);
        assert_eq!(Class::of(&Method::GET, "/api/auth/login"), Class::Read);
        assert_eq!(Class::of(&Method::GET, "/img/x.jpg"), Class::Read);
    }

    #[test]
    fn header_trusted_only_from_loopback() {
        let mut h = HeaderMap::new();
        h.insert("cf-connecting-ip", HeaderValue::from_static("198.51.100.9"));
        let lo: SocketAddr = "127.0.0.1:5000".parse().unwrap();
        let out: SocketAddr = "192.0.2.1:5000".parse().unwrap();
        assert_eq!(client_ip(lo, &h, "cf-connecting-ip"), ip("198.51.100.9"));
        assert_eq!(
            client_ip(out, &h, "cf-connecting-ip"),
            ip("192.0.2.1"),
            "a remote peer cannot name another address"
        );
        assert_eq!(client_ip(lo, &h, ""), ip("127.0.0.1"), "no header configured");
        assert_eq!(client_ip(lo, &HeaderMap::new(), "cf-connecting-ip"), ip("127.0.0.1"));
        h.insert("cf-connecting-ip", HeaderValue::from_static("2001:db8:1:2:3:4:5:6"));
        assert_eq!(client_ip(lo, &h, "cf-connecting-ip"), ip("2001:db8:1:2::"), "IPv6 counts by its /64");
        h.insert("cf-connecting-ip", HeaderValue::from_static("not an address"));
        assert_eq!(client_ip(lo, &h, "cf-connecting-ip"), ip("127.0.0.1"));
        let mapped: SocketAddr = "[::ffff:192.0.2.1]:5000".parse().unwrap();
        assert_eq!(client_ip(mapped, &h, "cf-connecting-ip"), ip("192.0.2.1"));
    }
}
