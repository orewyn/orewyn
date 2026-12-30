//! The certificate and key of this instance, and the TLS settings from them.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rustls::client::Resumption;
use rustls::crypto::CryptoProvider;
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::NoServerSessionStorage;
use rustls::{ClientConfig, ServerConfig};

use crate::net::link::error::LinkError;
use crate::net::link::name::{InstanceName, Peer, Role};
use crate::net::link::revocation::{self, Revocations};
use crate::net::link::token::TokenSigner;
use crate::net::link::trust::Trust;

/// This instance in its cluster: who it is, what it trusts and its key.
#[derive(Clone)]
pub struct Identity {
    name: InstanceName,
    role: Role,
    pub(crate) client: Arc<ClientConfig>,
    pub(crate) server: Arc<ServerConfig>,
    signer: TokenSigner,
    pub(crate) revocations: Arc<Revocations>,
}

fn bad(what: &str, e: impl std::fmt::Display) -> LinkError {
    LinkError::Certificate(format!("{what}: {e}"))
}

impl Identity {
    /// Loads `ca.pem`, `<name>.pem`, `<name>.key` and, if there is one,
    /// `crl.pem` from `dir`, as [`crate::net::link::certs`] writes them.
    ///
    /// # Errors
    ///
    /// Fails if a file cannot be read or used, or the CA did not sign the
    /// revocation list.
    pub fn load(dir: &Path, name: &InstanceName) -> Result<Self, LinkError> {
        let read = |file: String| {
            let path = dir.join(file);
            std::fs::read(&path).map_err(|e| bad(&path.display().to_string(), e))
        };
        let ca = read("ca.pem".to_owned())?;
        let ca_der = CertificateDer::from_pem_slice(&ca).map_err(|e| bad("CA certificate", e))?;
        Self::build(
            &ca,
            &read(format!("{name}.pem"))?,
            &read(format!("{name}.key"))?,
            Revocations::load(dir, ca_der)?,
        )
    }

    /// Like [`Identity::load`], from the file contents, with nothing revoked.
    ///
    /// # Errors
    ///
    /// Fails if the certificate does not name an instance or the key does
    /// not fit it.
    pub fn from_pem(ca: &[u8], cert: &[u8], key: &[u8]) -> Result<Self, LinkError> {
        Self::build(ca, cert, key, Revocations::none())
    }

    fn build(
        ca: &[u8],
        cert: &[u8],
        key: &[u8],
        revocations: Arc<Revocations>,
    ) -> Result<Self, LinkError> {
        let ca = CertificateDer::from_pem_slice(ca).map_err(|e| bad("CA certificate", e))?;
        let cert = CertificateDer::from_pem_slice(cert).map_err(|e| bad("certificate", e))?;
        let key = PrivateKeyDer::from_pem_slice(key).map_err(|e| bad("private key", e))?;
        let me = Peer::from_certificate(&cert)?;
        let signer = TokenSigner::new(key.secret_der())?;
        let trust = Trust::with_revocations(vec![ca], Arc::clone(&revocations))?;
        let provider: Arc<CryptoProvider> = Arc::clone(&trust.provider);
        let tls = |e| bad("TLS", e);
        let mut server = ServerConfig::builder_with_provider(Arc::clone(&provider))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(tls)?
            .with_client_cert_verifier(trust.client())
            .with_single_cert(vec![cert.clone()], key.clone_key())
            .map_err(tls)?;
        let mut client = ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(tls)?
            // Not dangerous: it is the webpki verifier, and refuses more.
            .dangerous()
            .with_custom_certificate_verifier(trust.server())
            .with_client_auth_cert(vec![cert], key)
            .map_err(tls)?;
        // Every link does the full handshake, so an expired certificate is
        // refused at the next link.
        server.session_storage = Arc::new(NoServerSessionStorage {});
        server.send_tls13_tickets = 0;
        client.resumption = Resumption::disabled();
        Ok(Self {
            name: me.name,
            role: me.role,
            client: Arc::new(client),
            server: Arc::new(server),
            signer,
            revocations,
        })
    }

    /// Reads `crl.pem` again every `every` and takes what it newly revokes:
    /// the next links refuse it, and open links to it end. Run it in a task
    /// of its own. It ends when nothing uses this identity any more.
    pub fn follow_revocations(&self, every: Duration) -> impl Future<Output = ()> + use<> {
        revocation::follow(Arc::downgrade(&self.revocations), every)
    }

    /// The instance name in the certificate.
    #[must_use]
    pub const fn name(&self) -> &InstanceName {
        &self.name
    }

    /// The role in the certificate.
    #[must_use]
    pub const fn role(&self) -> Role {
        self.role
    }

    /// Signs tokens with this instance's key.
    #[must_use]
    pub const fn signer(&self) -> &TokenSigner {
        &self.signer
    }
}
