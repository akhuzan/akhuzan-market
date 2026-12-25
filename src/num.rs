//! Token amounts as decimal strings, and the 32-byte words of ABI data.
//!
//! Eravon allows amounts up to ⌊(2^256 − 1) / 10000⌋, beyond any native integer, so sums and
//! the decimal-point shift work on digit strings.

use crate::crypto::hex_decode;

/// A non-negative decimal integer without sign or leading zeros (except `0` itself).
pub fn is_dec(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) && (s == "0" || !s.starts_with('0'))
}

/// The sum of two decimal integers.
pub fn dec_add(a: &str, b: &str) -> String {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut out = Vec::with_capacity(a.len().max(b.len()) + 1);
    let (mut i, mut j, mut carry) = (a.len(), b.len(), 0u8);
    while i > 0 || j > 0 || carry > 0 {
        let x = if i > 0 {
            i -= 1;
            a[i] - b'0'
        } else {
            0
        };
        let y = if j > 0 {
            j -= 1;
            b[j] - b'0'
        } else {
            0
        };
        let s = x + y + carry;
        out.push(b'0' + s % 10);
        carry = s / 10;
    }
    out.reverse();
    let s = String::from_utf8(out).unwrap_or_default();
    let t = s.trim_start_matches('0');
    if t.is_empty() {
        "0".into()
    } else {
        t.to_string()
    }
}

/// The smaller of two decimal integers.
pub fn dec_min<'a>(a: &'a str, b: &'a str) -> &'a str {
    if (a.len(), a) <= (b.len(), b) {
        a
    } else {
        b
    }
}

/// Order of two whole numbers written without leading zeros.
pub fn dec_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    (a.len(), a).cmp(&(b.len(), b))
}

/// Minimal units to a decimal price with `decimals` places, trailing zeros removed:
/// `268000000` with 6 places is `268`, `1500000` is `1.5`.
pub fn price(amount: &str, decimals: usize) -> String {
    let digits = amount.trim_start_matches('0');
    let padded = format!("{digits:0>width$}", width = decimals + 1);
    let (int, frac) = padded.split_at(padded.len() - decimals);
    let frac = frac.trim_end_matches('0');
    if frac.is_empty() {
        int.to_string()
    } else {
        format!("{int}.{frac}")
    }
}

/// The 32-byte words of hex ABI data (`0x…`), or None when it is not whole words.
pub fn words(data: &str) -> Option<Vec<[u8; 32]>> {
    let raw = hex_decode(data.strip_prefix("0x").unwrap_or(data))?;
    if raw.len() % 32 != 0 {
        return None;
    }
    Some(raw.chunks(32).map(|c| c.try_into().unwrap_or([0u8; 32])).collect())
}

/// A word as an unsigned integer, when it fits 128 bits.
pub fn word_u128(w: &[u8; 32]) -> Option<u128> {
    if w[..16].iter().any(|b| *b != 0) {
        return None;
    }
    Some(u128::from_be_bytes(w[16..].try_into().ok()?))
}

/// A word as a u64, when it fits.
pub fn word_u64(w: &[u8; 32]) -> Option<u64> {
    word_u128(w).and_then(|v| u64::try_from(v).ok())
}

/// A word holding an address (its top 12 bytes zero).
pub fn word_address(w: &[u8; 32]) -> Option<String> {
    if w[..12].iter().any(|b| *b != 0) {
        return None;
    }
    Some(format!("0x{}", crate::crypto::hex_encode(&w[12..])))
}

/// A word as a full decimal integer (any of its 256 bits).
pub fn word_dec(w: &[u8; 32]) -> String {
    // Repeated division of the big-endian bytes by 10.
    let mut n = w.to_vec();
    let mut digits = Vec::new();
    loop {
        let mut rem = 0u32;
        let mut nonzero = false;
        for b in n.iter_mut() {
            let cur = (rem << 8) | *b as u32;
            *b = (cur / 10) as u8;
            rem = cur % 10;
            nonzero |= *b != 0;
        }
        digits.push(b'0' + rem as u8);
        if !nonzero {
            break;
        }
    }
    digits.reverse();
    String::from_utf8(digits).unwrap_or_else(|_| "0".into())
}

/// `0x` + 64 hex digits of a word.
pub fn word_hex(w: &[u8; 32]) -> String {
    format!("0x{}", crate::crypto::hex_encode(w))
}

/// A word holding a byte offset into ABI data, as a word index (offsets are whole words).
fn word_index(w: &[u8; 32]) -> Option<usize> {
    let v = word_u64(w)?;
    if v % 32 != 0 {
        return None;
    }
    usize::try_from(v / 32).ok()
}

/// The head of the `Seat` struct `seatOf(bytes32,uint64)` answers (IGaleedVenue.sol): the
/// struct has a dynamic member, so the answer's first word is the offset of its head.
fn seat_head(w: &[[u8; 32]]) -> Option<usize> {
    word_index(w.first()?)
}

/// `Seat.accepted` (the seventh member) from a `seatOf` answer.
pub fn seat_accepted(data: &str) -> Option<u64> {
    let w = words(data)?;
    let head = seat_head(&w)?;
    word_u64(w.get(head.checked_add(6)?)?)
}

/// Most parties a seat is read with; Eravon's seats have five.
const MAX_PARTIES: usize = 16;

/// `Seat.parties` (the sixteenth member, an address array) from a `seatOf` answer. Eravon
/// fills it as [buyerKey, sellerKey, sellerFund, buyerPayout, sellerPayout].
pub fn seat_parties(data: &str) -> Option<Vec<String>> {
    let w = words(data)?;
    let head = seat_head(&w)?;
    let at = head.checked_add(word_index(w.get(head.checked_add(15)?)?)?)?;
    let n = usize::try_from(word_u64(w.get(at)?)?).ok()?;
    if n > MAX_PARTIES {
        return None;
    }
    (0..n).map(|i| word_address(w.get(at.checked_add(1)?.checked_add(i)?)?)).collect()
}

/// `0x`-prefixed hex quantity (JSON-RPC) to u64. Block numbers, log indexes and times are
/// stored as SQLite integers, so a quantity past i64::MAX is refused here rather than wrapped.
pub fn quantity(s: &str) -> Option<u64> {
    let h = s.strip_prefix("0x")?;
    if h.is_empty() || h.len() > 16 {
        return None;
    }
    u64::from_str_radix(h, 16).ok().filter(|v| *v <= i64::MAX as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A `seatOf` answer as Eravon's ABI encoder writes it: offset, 16 head words, the parties.
    fn seat(accepted: u64, parties: &[&str]) -> String {
        let mut w: Vec<String> = vec![format!("{:064x}", 32)];
        for i in 0..16 {
            w.push(match i {
                6 => format!("{accepted:064x}"),
                15 => format!("{:064x}", 16 * 32),
                _ => format!("{:064x}", 0),
            });
        }
        w.push(format!("{:064x}", parties.len()));
        for p in parties {
            w.push(format!("{:0>64}", p.trim_start_matches("0x")));
        }
        format!("0x{}", w.concat())
    }

    #[test]
    fn seat_answers() {
        let a = |n: u8| format!("0x{}", format!("{n:02x}").repeat(20));
        let ps = [a(1), a(2), a(3), a(4), a(5)];
        let refs: Vec<&str> = ps.iter().map(String::as_str).collect();
        let data = seat(1_797_000_000, &refs);
        assert_eq!(seat_accepted(&data), Some(1_797_000_000));
        assert_eq!(seat_parties(&data), Some(ps.to_vec()));
        // Malformed answers read as nothing, never as a panic.
        assert_eq!(seat_parties("0x"), None);
        assert_eq!(seat_parties(&data[..data.len() - 64]), None, "a party missing");
        let bad_offset = data.replacen(&format!("{:064x}", 32), &format!("{:064x}", 33), 1);
        assert_eq!(seat_parties(&bad_offset), None);
        let huge = data.replacen(&format!("{:064x}", 32), &"f".repeat(64), 1);
        assert_eq!(seat_parties(&huge), None);
        assert_eq!(seat_accepted(&huge), None);
        let many = data.replacen(
            &format!("{:064x}{}", 5, &format!("{:0>64}", "01".repeat(20))),
            &format!("{:064x}{}", 1u64 << 40, &format!("{:0>64}", "01".repeat(20))),
            1,
        );
        assert_eq!(seat_parties(&many), None);
    }

    #[test]
    fn decimals() {
        assert_eq!(dec_add("999", "1"), "1000");
        assert_eq!(dec_add("0", "0"), "0");
        assert_eq!(dec_add("268000000", "32000000"), "300000000");
        assert_eq!(price("268000000", 6), "268");
        assert_eq!(price("1500000", 6), "1.5");
        assert_eq!(price("1", 6), "0.000001");
        assert_eq!(price("0", 6), "0");
        assert_eq!(price("100000000000000", 6), "100000000");
        assert_eq!(dec_min("100", "99"), "99");
        assert_eq!(dec_min("5", "7"), "5");
        assert!(is_dec("10") && is_dec("0") && !is_dec("01") && !is_dec("") && !is_dec("1a"));
    }

    #[test]
    fn abi_words() {
        let mut w = [0u8; 32];
        w[31] = 255;
        w[30] = 1;
        assert_eq!(word_u64(&w), Some(511));
        assert_eq!(word_dec(&w), "511");
        assert_eq!(
            word_dec(&[0xff; 32]),
            "115792089237316195423570985008687907853269984665640564039457584007913129639935"
        );
        assert_eq!(word_dec(&[0; 32]), "0");
        assert!(word_u128(&[0xff; 32]).is_none());
        assert_eq!(words("0x").unwrap().len(), 0);
        assert!(words("0x00").is_none());
        assert_eq!(quantity("0x10"), Some(16));
        assert_eq!(quantity("0x"), None);
        assert_eq!(quantity("0x10000000000000000"), None);
        assert_eq!(quantity("0x8000000000000000"), None);
        assert_eq!(quantity("0x7fffffffffffffff"), Some(i64::MAX as u64));
        assert_eq!(quantity("10"), None);
    }
}
