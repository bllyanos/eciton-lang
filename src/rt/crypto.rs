//! Hashes, codes, passwords, signatures and secrets, with the crates `ring` and `argon2`. Nothing here
//! is written by ourselves but what goes around it: which numbers are used, and how the results look.

use crate::rt::{bytes, system};
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use argon2::{Algorithm, Argon2, Block, Params, Version};
use ring::rand::SystemRandom;
use ring::signature::{ECDSA_P256_SHA256_FIXED, ECDSA_P256_SHA256_FIXED_SIGNING, ED25519, EcdsaKeyPair, Ed25519KeyPair, KeyPair, RSA_PKCS1_2048_8192_SHA256, RSA_PKCS1_SHA256, RsaKeyPair, UnparsedPublicKey};
use ring::{digest, hmac, pbkdf2};
use std::num::NonZeroU32;

/// How Argon2id works on a password: with so many KiB of memory, so many times, in so many lanes.
/// It is what OWASP asks for. A hash says its own numbers, so these can grow.
const COST: (u32, u32, u32) = (19 * 1024, 2, 1);
/// A hash from elsewhere could ask for so much that nothing else goes on: 1 GiB, and 16 GiB of work.
const MOST_MEMORY: u32 = 1 << 20;
const MOST_WORK: u64 = 1 << 24;
const KIND: &str = "argon2id";
/// A hash from elsewhere could ask for so many that a thread never ends.
const MOST_ROUNDS: u32 = 20_000_000;
/// The kind of hash that `hash_password` made at first.
const OLD_KIND: &str = "pbkdf2-sha256";

pub fn sha256(data: &[u8]) -> Vec<u8> { digest::digest(&digest::SHA256, data).as_ref().into() }
pub fn sha512(data: &[u8]) -> Vec<u8> { digest::digest(&digest::SHA512, data).as_ref().into() }

pub fn hmac(key: &[u8], data: &[u8]) -> Vec<u8> {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), data).as_ref().into()
}

pub fn sha1(data: &[u8]) -> Vec<u8> { digest::digest(&digest::SHA1_FOR_LEGACY_USE_ONLY, data).as_ref().into() }

pub fn hmac_sha1(key: &[u8], data: &[u8]) -> Vec<u8> {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, key), data).as_ref().into()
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

/// Memory for one hash, right from the system and right back to it. `malloc` would keep some of it for
/// each thread, which is hundreds of MB after many hashes.
struct Room(*mut libc::c_void, usize);

impl Room {
    fn new(blocks: usize) -> Room {
        let size = blocks * size_of::<Block>();
        let at = unsafe { libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) };
        assert!(at != libc::MAP_FAILED, "no memory for the hash of a password");
        Room(at, size)
    }

    /// Blocks are numbers alone, so zeros are fine. They begin at a page, which is more than they need.
    fn blocks(&mut self) -> &mut [Block] {
        unsafe { std::slice::from_raw_parts_mut(self.0 as *mut Block, self.1 / size_of::<Block>()) }
    }
}

impl Drop for Room {
    fn drop(&mut self) {
        unsafe { libc::munmap(self.0, self.1) };
    }
}

/// None if these numbers make no sense, or are far too large.
pub fn argon2id(password: &str, salt: &[u8], (memory, rounds, lanes): (u32, u32, u32), size: usize) -> Option<Vec<u8>> {
    if memory > MOST_MEMORY || memory as u64 * rounds as u64 > MOST_WORK { return None }
    let params = Params::new(memory, rounds, lanes, Some(size)).ok()?;
    let mut room = Room::new(params.block_count());
    let mut out = vec![0; size];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params).hash_password_into_with_memory(password.as_bytes(), salt, &mut out, room.blocks()).ok()?;
    Some(out)
}

/// A hash with its kind, its numbers and its salt, in the format that others use too.
pub fn hash_password(password: &str) -> String {
    let salt = system::random_bytes(16);
    let hash = argon2id(password, &salt, COST, 32).unwrap();
    let (memory, rounds, lanes) = COST;
    format!("${KIND}$v=19$m={memory},t={rounds},p={lanes}${}${}", plain64(&salt), plain64(&hash))
}

/// The memory, the rounds and the lanes from `m=19456,t=2,p=1`.
fn cost(s: &str) -> Option<(u32, u32, u32)> {
    let mut parts = s.split(',');
    let mut next = |name: &str| parts.next()?.strip_prefix(name)?.strip_prefix('=')?.parse().ok();
    let all = (next("m")?, next("t")?, next("p")?);
    parts.next().is_none().then_some(all)
}

pub fn is_password(password: &str, hash: &str) -> bool {
    let parts: Vec<&str> = hash.split('$').collect();
    // A very short hash would fit many passwords, and an empty one all of them.
    let read = |salt: &str, hash: &str| Some((from_plain64(salt)?, from_plain64(hash).filter(|h| (16..=64).contains(&h.len()))?));
    match parts[..] {
        ["", KIND, "v=19", numbers, salt, hash] => (|| {
            let (salt, hash) = read(salt, hash)?;
            Some(is_same(&argon2id(password, &salt, cost(numbers)?, hash.len())?, &hash))
        })().unwrap_or(false),
        ["", OLD_KIND, rounds, salt, hash] => (|| {
            let rounds = rounds.strip_prefix("i=")?.parse().ok().filter(|r: &NonZeroU32| r.get() <= MOST_ROUNDS)?;
            let (salt, hash) = read(salt, hash)?;
            Some(hash.len() == 32 && pbkdf2::verify(pbkdf2::PBKDF2_HMAC_SHA256, rounds, &salt, password.as_bytes(), &hash).is_ok())
        })().unwrap_or(false),
        _ => false,
    }
}

/// Whether `hash_password` would make a stronger hash today.
pub fn is_outdated(hash: &str) -> bool {
    let parts: Vec<&str> = hash.split('$').collect();
    let ["", KIND, "v=19", numbers, _, _] = parts[..] else { return true };
    cost(numbers).is_none_or(|(memory, rounds, _)| memory < COST.0 || rounds < COST.1)
}

fn signer(secret: &[u8]) -> Result<Ed25519KeyPair, String> {
    Ed25519KeyPair::from_seed_unchecked(secret).map_err(|_| format!("a secret key has 32 bytes, and this one has {}", secret.len()))
}

/// The key that others may have, for one that nobody else may.
pub fn public_key(secret: &[u8]) -> Result<Vec<u8>, String> {
    Ok(signer(secret)?.public_key().as_ref().into())
}

pub fn sign(secret: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    Ok(signer(secret)?.sign(data).as_ref().into())
}

/// The points of small order, by their y and without the bit for the sign of x. `ring` takes them as keys, and then one
/// signature fits any data. The last two are 0 and 1 again, written as p and p + 1.
const WEAK: [&str; 7] = [
    "0000000000000000000000000000000000000000000000000000000000000000",
    "0100000000000000000000000000000000000000000000000000000000000000",
    "26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc05",
    "c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a",
    "ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
    "eeffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f",
];

/// Whether this is a public key that no secret key has. Neither is a secret, so the time does not matter.
fn is_weak(public: &[u8]) -> bool {
    let mut y = public.to_vec();
    if let Some(last) = y.last_mut() { *last &= 0x7f }
    WEAK.contains(&bytes::hex(&y).as_str())
}

pub fn is_signed(public: &[u8], data: &[u8], signature: &[u8]) -> bool {
    !is_weak(public) && UnparsedPublicKey::new(&ED25519, public).verify(data, signature).is_ok()
}

/// Signs with RSA. The key is in DER, as PKCS #1 has it, and ring looks whether its numbers fit together.
pub fn rsa_sign(key: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    let key = RsaKeyPair::from_der(key).map_err(|e| format!("this key cannot sign: {}", match e.to_string().as_str() {
        "TooSmall" => "it has fewer than 2048 bits".into(),
        "TooLarge" => "it has more than 4096 bits".into(),
        _ => "it is damaged".to_string(),
    }))?;
    let mut out = vec![0; key.public().modulus_len()];
    key.sign(&RSA_PKCS1_SHA256, &SystemRandom::new(), data, &mut out).map_err(|_| "this key cannot sign")?;
    Ok(out)
}

pub fn rsa_is_signed(key: &[u8], data: &[u8], signature: &[u8]) -> bool {
    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, key).verify(data, signature).is_ok()
}

pub fn p256_sign(secret: &[u8], public: &[u8], data: &[u8]) -> Result<Vec<u8>, String> {
    let by_chance = SystemRandom::new();
    let key = EcdsaKeyPair::from_private_key_and_public_key(&ECDSA_P256_SHA256_FIXED_SIGNING, secret, public, &by_chance).map_err(|_| "this key is damaged, or for another curve than P-256")?;
    Ok(key.sign(&by_chance, data).map_err(|_| "this key cannot sign")?.as_ref().into())
}

pub fn p256_is_signed(public: &[u8], data: &[u8], signature: &[u8]) -> bool {
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, public).verify(data, signature).is_ok()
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
        assert!(hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$") && hash != hash_password("a") && is_password("a", &hash) && !is_password("b", &hash));
        for bad in ["", "a", "$pbkdf2-sha256$i=1000$c2FsdA$", "$pbkdf2-sha256$i=0$c2FsdA$c2FsdA", "$pbkdf2-sha256$i=4000000000$c2FsdA$c2FsdA", "$argon2id$v=19$m=1$a$b", "$argon2id$v=19$m=19456,t=2,p=1$c2FsdHNhbHQ$", "$argon2id$v=19$m=4294967295,t=4294967295,p=1$c2FsdHNhbHQ$c2FsdHNhbHRzYWx0c2FsdA", "$argon2id$v=19$m=0,t=0,p=0$c2FsdHNhbHQ$c2FsdHNhbHRzYWx0c2FsdA", "$pbkdf2-sha256$i=1$!$!"] { assert!(!is_password("a", bad) && !is_password("", bad), "{bad}") }
    }

    #[test]
    fn knows_which_passwords_need_a_new_hash() {
        assert!(!is_outdated(&hash_password("a")) && !is_outdated("$argon2id$v=19$m=65536,t=3,p=4$a$b"));
        for old in ["$pbkdf2-sha256$i=600000$a$b", "$argon2id$v=19$m=4096,t=3,p=1$a$b", "$argon2id$v=19$m=19456,t=1,p=1$a$b", "$argon2id$v=19$m=19456$a$b", ""] { assert!(is_outdated(old), "{old}") }
        // Many at once wait for each other, and all get through.
        let all: Vec<_> = (0..40).map(|i| std::thread::spawn(move || argon2id(&i.to_string(), b"saltsalt", (64, 1, 1), 32).unwrap())).collect();
        let all: std::collections::HashSet<_> = all.into_iter().map(|t| t.join().unwrap()).collect();
        assert_eq!(all.len(), 40);
    }

    #[test]
    fn signs_like_everybody() {
        let of = |s: &str| bytes::from_hex(s).unwrap();
        // The first two tests of RFC 8032.
        for (secret, public, data, signature) in [
            ("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60", "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a", "", "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"),
            ("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb", "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c", "72", "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00"),
        ] {
            assert_eq!(public_key(&of(secret)), Ok(of(public)));
            assert_eq!(sign(&of(secret), &of(data)), Ok(of(signature)));
            assert!(is_signed(&of(public), &of(data), &of(signature)));
            assert!(!is_signed(&of(public), b"r!", &of(signature)) && !is_signed(&[7; 32], &of(data), &of(signature)) && !is_signed(b"", &of(data), &of(signature)) && !is_signed(&of(public), &of(data), b""));
        }
        assert!(sign(b"short", b"").is_err() && public_key(&[0; 64]).is_err());
        // With this key, R = 1 and s = 0 would be a signature of everything.
        let one = [&[1][..], &[0; 31]].concat();
        let all = [&one[..], &[0; 32]].concat();
        assert!(UnparsedPublicKey::new(&ED25519, &one).verify(b"anything", &all).is_ok() && !is_signed(&one, b"anything", &all));
        for weak in WEAK { for sign in [0, 0x80] { let mut key = of(weak); key[31] |= sign; assert!(is_weak(&key)) } }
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
