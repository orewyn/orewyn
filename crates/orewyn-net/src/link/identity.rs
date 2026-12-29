//! The certificate and key of this instance, and the TLS settings from them.

use std::path::Path;
use std::sync::Arc;

use rustls::client::Resumption;
use rustls::crypto::{CryptoProvider, aws_lc_rs};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::server::{NoServerSessionStorage, WebPkiClientVerifier};
use rustls::{ClientConfig, RootCertStore, ServerConfig};

use crate::net::link::error::LinkError;
use crate::net::link::name::{InstanceName, Peer, Role};
use crate::net::link::token::TokenSigner;
use crate::net::link::validity::CaDates;

/// This instance in its cluster: who it is, what it trusts and its key.
#[derive(Clone)]
pub struct Identity {
    name: InstanceName,
    role: Role,
    pub(crate) ca: CaDates,
    pub(crate) client: Arc<ClientConfig>,
    pub(crate) server: Arc<ServerConfig>,
    signer: TokenSigner,
}

fn bad(what: &str, e: impl std::fmt::Display) -> LinkError {
    LinkError::Certificate(format!("{what}: {e}"))
}

impl Identity {
    /// Loads `ca.pem`, `<name>.pem` and `<name>.key` from `dir`, as
    /// [`crate::net::link::certs`] writes them.
    ///
    /// # Errors
    ///
    /// Fails if a file cannot be read or used.
    pub fn load(dir: &Path, name: &InstanceName) -> Result<Self, LinkError> {
        let read = |file: String| {
            let path = dir.join(file);
            std::fs::read(&path).map_err(|e| bad(&path.display().to_string(), e))
        };
        Self::from_pem(
            &read("ca.pem".to_owned())?,
            &read(format!("{name}.pem"))?,
            &read(format!("{name}.key"))?,
        )
    }

    /// Like [`Identity::load`], from the file contents.
    ///
    /// # Errors
    ///
    /// Fails if the certificate does not name an instance or the key does
    /// not fit it. A CA outside its dates is refused at each link, not here.
    pub fn from_pem(ca: &[u8], cert: &[u8], key: &[u8]) -> Result<Self, LinkError> {
        let ca = CertificateDer::from_pem_slice(ca).map_err(|e| bad("CA certificate", e))?;
        let cert = CertificateDer::from_pem_slice(cert).map_err(|e| bad("certificate", e))?;
        let key = PrivateKeyDer::from_pem_slice(key).map_err(|e| bad("private key", e))?;
        let me = Peer::from_certificate(&cert)?;
        let signer = TokenSigner::new(key.secret_der())?;
        let dates = CaDates::of(&ca)?;
        let mut roots = RootCertStore::empty();
        roots.add(ca).map_err(|e| bad("CA certificate", e))?;
        let roots = Arc::new(roots);
        let provider: Arc<CryptoProvider> = Arc::new(aws_lc_rs::default_provider());
        let tls = |e| bad("TLS", e);
        let verifier =
            WebPkiClientVerifier::builder_with_provider(Arc::clone(&roots), Arc::clone(&provider))
                .build()
                .map_err(|e| bad("CA certificate", e))?;
        let mut server = ServerConfig::builder_with_provider(Arc::clone(&provider))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(tls)?
            .with_client_cert_verifier(verifier)
            .with_single_cert(vec![cert.clone()], key.clone_key())
            .map_err(tls)?;
        let mut client = ClientConfig::builder_with_provider(provider)
            .with_protocol_versions(&[&rustls::version::TLS13])
            .map_err(tls)?
            .with_root_certificates(roots)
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
            ca: dates,
            client: Arc::new(client),
            server: Arc::new(server),
            signer,
        })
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
