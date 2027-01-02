//! How two nodes meet: over TLS, and both prove that they know the secret of the cluster. The key of a node is
//! made of that secret, so all of them have the same one, and whoever shows it belongs to them. There are no
//! certificates. What they talk about after that is in `actors/far.rs`.

use crate::rt::{crypto, net};
use ring::signature::{Ed25519KeyPair, KeyPair};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::AlwaysResolvesClientRawPublicKeys;
use rustls::crypto::{verify_tls13_signature_with_raw_key, CryptoProvider};
use rustls::pki_types::{CertificateDer, PrivatePkcs8KeyDer, ServerName, SubjectPublicKeyInfoDer, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::server::AlwaysResolvesServerRawPublicKeys;
use rustls::sign::CertifiedKey;
use rustls::{CertificateError, ClientConfig, ClientConnection, Connection, DigitallySignedStruct, DistinguishedName, Error, ServerConfig, ServerConnection, SignatureScheme};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Whoever may try as often as they like should still not find it.
pub const SHORTEST: usize = 16;
/// What the first bytes of the two forms say that have room for a key of Ed25519.
const PRIVATE: [u8; 16] = [0x30, 0x2e, 2, 1, 0, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 4, 0x22, 4, 0x20];
const PUBLIC: [u8; 12] = [0x30, 0x2a, 0x30, 5, 6, 3, 0x2b, 0x65, 0x70, 3, 0x21, 0];
/// Two that meet do not take longer.
const GREETING: Duration = Duration::from_secs(5);
/// What a node says about itself is smaller.
const MOST: usize = 64 << 20;

#[derive(Debug)]
pub enum Problem {
    /// The other side does not have the same secret.
    Stranger,
    Other(String),
}

/// What a node needs to meet others.
pub struct Key {
    client: Arc<ClientConfig>,
    server: Arc<ServerConfig>,
}

/// Lets nobody in who has another key.
#[derive(Debug)]
struct Same {
    key: Vec<u8>,
    provider: Arc<CryptoProvider>,
}

impl Same {
    fn look(&self, shown: &CertificateDer) -> Result<(), Error> {
        // This one is no secret, as opposed to what the signature proves.
        if shown.as_ref() == self.key { Ok(()) } else { Err(Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure)) }
    }

    fn proves(&self, message: &[u8], shown: &CertificateDer, signature: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature_with_raw_key(message, &SubjectPublicKeyInfoDer::from(shown.as_ref()), signature, &self.provider.signature_verification_algorithms)
    }
}

const OLD: &str = "nodes only speak TLS 1.3";

impl ServerCertVerifier for Same {
    fn verify_server_cert(&self, shown: &CertificateDer, _: &[CertificateDer], _: &ServerName, _: &[u8], _: UnixTime) -> Result<ServerCertVerified, Error> {
        self.look(shown).map(|()| ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { Err(Error::General(OLD.into())) }
    fn verify_tls13_signature(&self, message: &[u8], shown: &CertificateDer, signature: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { self.proves(message, shown, signature) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { vec![SignatureScheme::ED25519] }
    fn requires_raw_public_keys(&self) -> bool { true }
}

impl ClientCertVerifier for Same {
    fn root_hint_subjects(&self) -> &[DistinguishedName] { &[] }
    fn verify_client_cert(&self, shown: &CertificateDer, _: &[CertificateDer], _: UnixTime) -> Result<ClientCertVerified, Error> {
        self.look(shown).map(|()| ClientCertVerified::assertion())
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer, _: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { Err(Error::General(OLD.into())) }
    fn verify_tls13_signature(&self, message: &[u8], shown: &CertificateDer, signature: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> { self.proves(message, shown, signature) }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> { vec![SignatureScheme::ED25519] }
    fn requires_raw_public_keys(&self) -> bool { true }
}

impl Key {
    /// Takes a moment on purpose: whoever asks a node for its key could try secrets at home.
    pub fn new(secret: &str) -> Result<Key, String> {
        if cfg!(feature = "small") { return Err(super::NO_TLS.into()) }
        if secret.len() < SHORTEST { return Err(format!("the secret of a cluster has at least {SHORTEST} letters, as `openssl rand -hex 32` makes them")) }
        let seed = crypto::argon2id(secret, b"a cluster of Eciton", (19_456, 2, 1), 32).ok_or("no key can be made of this secret")?;
        let pair = Ed25519KeyPair::from_seed_unchecked(&seed).map_err(|e| e.to_string())?;
        let key = [&PUBLIC[..], pair.public_key().as_ref()].concat();
        #[allow(deprecated)] // for the reason that stands in `client.rs`
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let own = PrivatePkcs8KeyDer::from([&PRIVATE[..], &seed].concat());
        let own = provider.key_provider.load_private_key(own.into()).map_err(|e| e.to_string())?;
        let own = Arc::new(CertifiedKey::new(vec![CertificateDer::from(key.clone())], own));
        let same = Arc::new(Same { key, provider: provider.clone() });
        let v13 = &[&rustls::version::TLS13];
        let client = ClientConfig::builder_with_provider(provider.clone()).with_protocol_versions(v13).map_err(|e| e.to_string())?
            .dangerous().with_custom_certificate_verifier(same.clone()).with_client_cert_resolver(Arc::new(AlwaysResolvesClientRawPublicKeys::new(own.clone())));
        let server = ServerConfig::builder_with_provider(provider).with_protocol_versions(v13).map_err(|e| e.to_string())?
            .with_client_cert_verifier(same).with_cert_resolver(Arc::new(AlwaysResolvesServerRawPublicKeys::new(own)));
        Ok(Key { client: Arc::new(client), server: Arc::new(server) })
    }
}

/// A connection with another node, while the two get to know each other.
pub struct Meeting {
    pub tls: Connection,
    pub socket: TcpStream,
    until: Instant,
}

/// A connection until some moment. A limit for each piece alone would let somebody go on for ever, byte by byte.
struct Timed<'a>(&'a TcpStream, Instant);

impl Timed<'_> {
    fn left(&self) -> std::io::Result<Option<Duration>> {
        let left = self.1.saturating_duration_since(Instant::now());
        if left.is_zero() { Err(std::io::ErrorKind::TimedOut.into()) } else { Ok(Some(left)) }
    }
}

impl Read for Timed<'_> {
    fn read(&mut self, to: &mut [u8]) -> std::io::Result<usize> {
        self.0.set_read_timeout(self.left()?)?;
        self.0.read(to)
    }
}

impl Write for Timed<'_> {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.set_write_timeout(self.left()?)?;
        self.0.write(data)
    }
    fn flush(&mut self) -> std::io::Result<()> { self.0.flush() }
}

impl Meeting {
    /// `calls` says which of the two began.
    pub fn new(socket: TcpStream, key: &Key, calls: bool) -> Result<Meeting, Problem> {
        let other = |e: std::io::Error| Problem::Other(net::reason(&e));
        socket.set_nodelay(true).map_err(other)?;
        let general = |e: Error| Problem::Other(e.to_string());
        let mut tls = if calls { ClientConnection::new(key.client.clone(), ServerName::try_from("eciton").unwrap()).map_err(general)?.into() } else { Connection::from(ServerConnection::new(key.server.clone()).map_err(general)?) };
        // Whoever writes decides how much waits.
        tls.set_buffer_limit(None);
        Ok(Meeting { tls, socket, until: Instant::now() + GREETING })
    }

    fn problem(e: std::io::Error) -> Problem {
        match e.get_ref().and_then(|e| e.downcast_ref::<Error>()) {
            // This side saw another key, or the other one did, or it wanted none.
            Some(Error::InvalidCertificate(_) | Error::AlertReceived(_) | Error::PeerIncompatible(_) | Error::NoCertificatesPresented) => Problem::Stranger,
            Some(Error::InvalidMessage(_)) => Problem::Other("it is no node of a cluster".into()),
            Some(e) => Problem::Other(e.to_string()),
            None if e.kind() == std::io::ErrorKind::UnexpectedEof => Problem::Other("it hung up".into()),
            None => Problem::Other(net::reason(&e)),
        }
    }

    pub fn say(&mut self, data: &[u8]) -> Result<(), Problem> {
        let mut line = Timed(&self.socket, self.until);
        let mut write = || {
            self.tls.writer().write_all(&(data.len() as u32).to_le_bytes())?;
            self.tls.writer().write_all(data)?;
            while self.tls.is_handshaking() || self.tls.wants_write() { self.tls.complete_io(&mut line)?; }
            Ok(())
        };
        write().map_err(Self::problem)
    }

    pub fn hear(&mut self) -> Result<Vec<u8>, Problem> {
        let mut size = [0; 4];
        self.fill(&mut size).map_err(Self::problem)?;
        let size = u32::from_le_bytes(size) as usize;
        if size > MOST { return Err(Problem::Other("it says too much about itself".into())) }
        let mut data = vec![0; size];
        self.fill(&mut data).map_err(Self::problem)?;
        Ok(data)
    }

    fn fill(&mut self, mut data: &mut [u8]) -> std::io::Result<()> {
        while !data.is_empty() {
            match self.tls.reader().read(data) {
                Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()),
                Ok(n) => data = &mut data[n..],
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => if self.tls.complete_io(&mut Timed(&self.socket, self.until))? == (0, 0) { return Err(std::io::ErrorKind::UnexpectedEof.into()) },
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn meet(a: &'static str, b: &'static str) -> (Result<Vec<u8>, Problem>, Result<Vec<u8>, Problem>) {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = door.local_addr().unwrap();
        let talk = |mut m: Meeting, own: &[u8]| m.say(own).and_then(|()| m.hear());
        let called = std::thread::spawn(move || talk(Meeting::new(door.accept().unwrap().0, &Key::new(b).unwrap(), false).unwrap(), b"b"));
        let calls = talk(Meeting::new(TcpStream::connect(at).unwrap(), &Key::new(a).unwrap(), true).unwrap(), b"a");
        (calls, called.join().unwrap())
    }

    #[test]
    fn only_those_with_the_same_secret_meet() {
        let (a, b) = meet("a secret of enough letters", "a secret of enough letters");
        assert_eq!((a.unwrap(), b.unwrap()), (b"b".to_vec(), b"a".to_vec()));
        let (a, b) = meet("a secret of enough letters", "another secret of the same kind");
        assert!(matches!(a, Err(Problem::Stranger)), "{a:?}");
        assert!(b.is_err());
        assert!(Key::new("too short").is_err());
    }

    #[test]
    fn nobody_gets_in_without_a_key() {
        let door = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = door.local_addr().unwrap();
        let key = Key::new("a secret of enough letters").unwrap();
        let (server, provider) = (key.server.clone(), key.client.crypto_provider().clone());
        let called = std::thread::spawn(move || Meeting { tls: Connection::from(ServerConnection::new(server).unwrap()), socket: door.accept().unwrap().0, until: Instant::now() + GREETING }.hear());
        // This one takes any key and shows none.
        let shown = Same { key: public_of("a secret of enough letters"), provider: provider.clone() };
        let config = ClientConfig::builder_with_provider(provider).with_protocol_versions(&[&rustls::version::TLS13]).unwrap().dangerous().with_custom_certificate_verifier(Arc::new(shown)).with_no_client_auth();
        let mut m = Meeting { tls: ClientConnection::new(Arc::new(config), ServerName::try_from("eciton").unwrap()).unwrap().into(), socket: TcpStream::connect(at).unwrap(), until: Instant::now() + GREETING };
        let _ = m.say(b"let me in");
        assert!(called.join().unwrap().is_err());
    }

    fn public_of(secret: &str) -> Vec<u8> {
        let seed = crypto::argon2id(secret, b"a cluster of Eciton", (19_456, 2, 1), 32).unwrap();
        [&PUBLIC[..], Ed25519KeyPair::from_seed_unchecked(&seed).unwrap().public_key().as_ref()].concat()
    }
}
