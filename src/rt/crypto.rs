//! Hashes, codes, passwords and secrets, with the crate `ring`. Nothing here is written by
//! ourselves but what goes around it: which numbers are used, and how the results look.

use crate::rt::{bytes, system};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::{digest, hmac, pbkdf2};
use std::num::NonZeroU32;

/// What OWASP asks for with this kind of hash. A hash says its own number, so this can grow.
const ROUNDS: u32 = 600_000;
/// A hash from elsewhere could ask for so many that a thread never ends.
const MOST_ROUNDS: u32 = 20_000_000;
const KIND: &str = "pbkdf2-sha256";

pub fn sha256(data: &[u8]) -> Vec<u8> { digest::digest(&digest::SHA256, data).as_ref().into() }
pub fn sha512(data: &[u8]) -> Vec<u8> { digest::digest(&digest::SHA512, data).as_ref().into() }

pub fn hmac(key: &[u8], data: &[u8]) -> Vec<u8> {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), data).as_ref().into()
}

pub fn is_hmac(key: &[u8], data: &[u8], code: &[u8]) -> bool {
    hmac::verify(&hmac::Key::new(hmac::HMAC_SHA256, key), data, code).is_ok()
}

/// Whether both are the same, in a time that does not say where they differ. The codes of
/// both under a key by chance are compared, so not even their lengths matter.
pub fn is_same(a: &[u8], b: &[u8]) -> bool {
    let key = system::random_bytes(32);
    is_hmac(&key, a, &hmac(&key, b))
}

fn plain64(data: &[u8]) -> String { bytes::base64(data).trim_end_matches('=').into() }

fn from_plain64(s: &str) -> Option<Vec<u8>> {
    if s.contains('=') { return None }
    bytes::from_base64(&format!("{s}{}", "=".repeat((4 - s.len() % 4) % 4)))
}

/// How often a password goes through the hash, if that is a number that makes sense.
pub fn rounds(n: i64) -> Result<NonZeroU32, String> {
    u32::try_from(n).ok().and_then(NonZeroU32::new).filter(|r| r.get() <= MOST_ROUNDS).ok_or(format!("a key takes 1 to {MOST_ROUNDS} rounds, and not {n}"))
}

pub fn derived(password: &str, salt: &[u8], rounds: NonZeroU32) -> [u8; 32] {
    let mut out = [0; 32];
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, rounds, salt, password.as_bytes(), &mut out);
    out
}

/// A hash with its kind, its rounds and its salt, in the format that others use too.
pub fn hash_password(password: &str) -> String {
    let salt = system::random_bytes(16);
    format!("${KIND}$i={ROUNDS}${}${}", plain64(&salt), plain64(&derived(password, &salt, NonZeroU32::new(ROUNDS).unwrap())))
}

pub fn is_password(password: &str, hash: &str) -> bool {
    let parts: Vec<&str> = hash.split('$').collect();
    let ["", KIND, rounds, salt, hash] = parts[..] else { return false };
    let Some(rounds) = rounds.strip_prefix("i=").and_then(|r| r.parse().ok()).filter(|r: &NonZeroU32| r.get() <= MOST_ROUNDS) else { return false };
    let (Some(salt), Some(hash)) = (from_plain64(salt), from_plain64(hash)) else { return false };
    // An empty hash would fit every password.
    hash.len() == 32 && pbkdf2::verify(pbkdf2::PBKDF2_HMAC_SHA256, rounds, &salt, password.as_bytes(), &hash).is_ok()
}

/// 256 bits by chance, with letters that can stand in an address.
pub fn token() -> String {
    plain64(&system::random_bytes(32)).replace('+', "-").replace('/', "_")
}

fn key(key: &[u8]) -> Result<LessSafeKey, String> {
    UnboundKey::new(&AES_256_GCM, key).map(LessSafeKey::new).map_err(|_| format!("a key has 32 bytes, and this one has {}", key.len()))
}

/// Encrypts with AES-256-GCM. What may be seen only once, the nonce, is taken by chance and
/// stands in front.
pub fn seal(with: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    let nonce: [u8; NONCE_LEN] = system::random_bytes(NONCE_LEN).try_into().unwrap();
    let mut body = data.to_vec();
    key(with)?.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut body).map_err(|_| "this is too much to encrypt at once")?;
    Ok([&nonce[..], &body].concat())
}

pub fn open(with: &[u8], sealed: &[u8]) -> Result<Vec<u8>, String> {
    let wrong = "this was not sealed with this key, or somebody changed it";
    let key = key(with)?;
    let (nonce, body) = sealed.split_at_checked(NONCE_LEN).ok_or(wrong)?;
    let mut body = body.to_vec();
    let size = key.open_in_place(Nonce::try_assume_unique_for_key(nonce).unwrap(), Aad::empty(), &mut body).map_err(|_| wrong)?.len();
    body.truncate(size);
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_like_everybody() {
        let hex = |b: Vec<u8>| bytes::hex(&b);
        assert_eq!(hex(sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(hex(sha512(b"abc")).starts_with("ddaf35a193617abacc417349ae204131"));
        // The second case of RFC 4231.
        let code = hmac(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(hex(code.clone()), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        assert!(is_hmac(b"Jefe", b"what do ya want for nothing?", &code) && !is_hmac(b"Jeff", b"what do ya want for nothing?", &code) && !is_hmac(b"Jefe", b"", &code[..8]));
        assert!(is_same(b"", b"") && is_same(b"ab", b"ab") && !is_same(b"ab", b"abc") && !is_same(b"ab", b"ac"));
    }

    #[test]
    fn keeps_passwords() {
        // Made with `hashlib.pbkdf2_hmac` of Python.
        let known = "$pbkdf2-sha256$i=1000$c2FsdHNhbHRzYWx0c2FsdA$KNOWN";
        let known = known.replace("KNOWN", include_str!("../../tests/pbkdf2.txt").trim());
        assert!(is_password("héllo", &known) && !is_password("hello", &known) && !is_password("", &known));
        let hash = hash_password("a");
        assert!(hash.starts_with("$pbkdf2-sha256$i=600000$") && hash != hash_password("a") && is_password("a", &hash) && !is_password("b", &hash));
        for bad in ["", "a", "$pbkdf2-sha256$i=1000$c2FsdA$", "$pbkdf2-sha256$i=0$c2FsdA$c2FsdA", "$pbkdf2-sha256$i=4000000000$c2FsdA$c2FsdA", "$argon2id$v=19$m=1$a$b", "$pbkdf2-sha256$i=1$!$!"] { assert!(!is_password("a", bad) && !is_password("", bad), "{bad}") }
    }

    #[test]
    fn seals_and_opens() {
        let with = [7; 32];
        for data in [&b""[..], b"hello", &[0; 10_000]] {
            let sealed = seal(&with, data).unwrap();
            assert_eq!(open(&with, &sealed).as_deref(), Ok(data));
            assert!(sealed != seal(&with, data).unwrap() && open(&[8; 32], &sealed).is_err() && open(&with, &sealed[..sealed.len() - 1]).is_err());
            for i in [0, 12, sealed.len() - 1] { let mut other = sealed.clone(); other[i] ^= 1; assert!(open(&with, &other).is_err()) }
        }
        assert!(seal(b"short", b"").is_err() && open(b"short", &[0; 40]).is_err() && open(&with, b"").is_err());
        assert!(token().len() == 43 && token() != token() && token().bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
    }
}
