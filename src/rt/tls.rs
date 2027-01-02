//! TLS, the side of the server: the certificate that a port shows, and new ones that take its place in
//! the files while the program runs.

use crate::rt::{data::Data, log, net};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, pem};
use rustls::{InconsistentKeys, ServerConfig, ServerConnection};
use std::os::unix::fs::MetadataExt;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// So often somebody looks whether there are new files, if there are new connections at all.
const LOOK: Duration = Duration::from_secs(1);
/// Files that were wrong are tried again after so long, also if they did not change.
const TRY_AGAIN: Duration = Duration::from_secs(60);

/// What tells a file from the one that was there before: its place on the disk, and when it changed.
type Stamp = [Option<(u64, u64, i64, i64)>; 2];

/// The certificate of a port, and the files it comes from.
pub struct Papers {
    certificate: String,
    key: String,
    protocols: &'static [&'static [u8]],
    config: Arc<ServerConfig>,
    stamp: Stamp,
    looked: Instant,
    failed: Option<Instant>,
}

impl Papers {
    pub fn read(certificate: &str, key: &str, protocols: &'static [&'static [u8]]) -> Result<Papers, String> {
        if cfg!(feature = "small") { return Err(super::NO_TLS.into()) }
        // Before they are read: what changes in the meantime is read again.
        let stamp = stamp(certificate, key);
        let config = config(certificate, key, protocols)?;
        Ok(Papers { certificate: certificate.into(), key: key.into(), protocols, config, stamp, looked: Instant::now(), failed: None })
    }

    /// The beginning of a connection. If the files changed, it is with what is in there now.
    pub fn greet(&mut self) -> Option<ServerConnection> {
        if self.looked.elapsed() >= LOOK { self.look() }
        ServerConnection::new(self.config.clone()).ok()
    }

    fn look(&mut self) {
        self.looked = Instant::now();
        let now = stamp(&self.certificate, &self.key);
        if now == self.stamp && self.failed.is_none_or(|at| at.elapsed() < TRY_AGAIN) { return }
        self.stamp = now;
        match config(&self.certificate, &self.key, self.protocols) {
            Ok(new) => (self.config, self.failed) = (new, None),
            // The two files never change at the same moment, so this can be over at the next look.
            Err(why) => {
                log::write(log::Level::Warn, "the new certificate cannot be used, and the old one stays", vec![("reason".into(), Data::Text(why.into()))], "tls", None);
                self.failed = Some(Instant::now());
            }
        }
    }
}

fn stamp(certificate: &str, key: &str) -> Stamp {
    [certificate, key].map(|f| std::fs::metadata(f).ok().map(|m| (m.dev(), m.ino(), m.ctime(), m.ctime_nsec())))
}

fn config(certificate: &str, key: &str, protocols: &[&[u8]]) -> Result<Arc<ServerConfig>, String> {
    use rustls::pki_types::pem::PemObject;
    let wrong = |what: &str, file: &str, why: &str| format!("cannot use the {what} in {file}: {why}");
    let explain = |e: pem::Error, none: &str| match e {
        pem::Error::Io(e) => net::reason(&e),
        pem::Error::NoItemsFound => none.into(),
        _ => "it is no good PEM".into(),
    };
    let chain = CertificateDer::pem_file_iter(certificate).and_then(Iterator::collect::<Result<Vec<_>, _>>);
    let chain = chain.map_err(|e| wrong("certificate", certificate, &explain(e, "")))?;
    if chain.is_empty() { return Err(wrong("certificate", certificate, "there is none. It begins with `-----BEGIN CERTIFICATE-----`")) }
    let secret = PrivateKeyDer::from_pem_file(key).map_err(|e| wrong("key", key, &explain(e, "there is none, or it has a password")))?;
    #[allow(deprecated)] // for the reason that stands in `client.rs`
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let mut config = ServerConfig::builder_with_provider(provider).with_safe_default_protocol_versions().map_err(|e| e.to_string())?
        .with_no_client_auth().with_single_cert(chain, secret).map_err(|e| match e {
            rustls::Error::InconsistentKeys(InconsistentKeys::KeyMismatch) => wrong("key", key, &format!("it belongs to another certificate than the one in {certificate}")),
            rustls::Error::InvalidCertificate(_) => wrong("certificate", certificate, &e.to_string()),
            e => wrong("key", key, &e.to_string()),
        })?;
    // Whoever comes back proves with a ticket that it was here, and this side keeps nothing.
    config.ticketer = rustls::crypto::ring::Ticketer::new().map_err(|e| e.to_string())?;
    config.alpn_protocols = protocols.iter().map(|p| p.to_vec()).collect();
    Ok(Arc::new(config))
}
