//! Whose certificates a link accepts.

use std::sync::Arc;

use rustls::RootCertStore;
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::ServerCertVerifier;
use rustls::crypto::{CryptoProvider, aws_lc_rs};
use rustls::pki_types::CertificateDer;
use rustls::server::WebPkiClientVerifier;
use rustls::server::danger::ClientCertVerifier;

use crate::net::link::dated::Dated;
use crate::net::link::error::LinkError;
use crate::net::link::revocation::Revocations;
use crate::net::link::validity::CaDates;

/// The verification of the other side's certificate, for one cluster CA. The
/// dialer checks a listener with [`Trust::server`], the listener a dialer with
/// [`Trust::client`].
#[derive(Clone)]
pub struct Trust {
    pub(super) provider: Arc<CryptoProvider>,
    server: Arc<dyn ServerCertVerifier>,
    client: Arc<dyn ClientCertVerifier>,
}

impl Trust {
    /// Trusts the certificates that lead to one of `roots`, while each of
    /// `roots` is within its dates.
    ///
    /// # Errors
    ///
    /// Fails if `roots` is empty or one of them cannot be a CA.
    pub fn new(roots: Vec<CertificateDer<'_>>) -> Result<Self, LinkError> {
        Self::with_revocations(roots, Revocations::none())
    }

    /// Like [`Trust::new`], and refuses what `revocations` revokes.
    pub(crate) fn with_revocations(
        roots: Vec<CertificateDer<'_>>,
        revocations: Arc<Revocations>,
    ) -> Result<Self, LinkError> {
        let bad =
            |e: &dyn std::fmt::Display| LinkError::Certificate(format!("CA certificate: {e}"));
        let mut store = RootCertStore::empty();
        let mut cas = Vec::new();
        for root in roots {
            cas.push(CaDates::of(&root)?);
            store.add(root).map_err(|e| bad(&e))?;
        }
        let store = Arc::new(store);
        let provider: Arc<CryptoProvider> = Arc::new(aws_lc_rs::default_provider());
        let server =
            WebPkiServerVerifier::builder_with_provider(Arc::clone(&store), Arc::clone(&provider))
                .build()
                .map_err(|e| bad(&e))?;
        let client = WebPkiClientVerifier::builder_with_provider(store, Arc::clone(&provider))
            .build()
            .map_err(|e| bad(&e))?;
        let cas: Arc<[CaDates]> = cas.into();
        Ok(Self {
            provider,
            server: Arc::new(Dated {
                cas: Arc::clone(&cas),
                inner: server,
                revocations: Arc::clone(&revocations),
            }),
            client: Arc::new(Dated {
                cas,
                inner: client,
                revocations,
            }),
        })
    }

    /// Checks the certificate of a listener.
    #[must_use]
    pub fn server(&self) -> Arc<dyn ServerCertVerifier> {
        Arc::clone(&self.server)
    }

    /// Checks the certificate of a dialer.
    #[must_use]
    pub fn client(&self) -> Arc<dyn ClientCertVerifier> {
        Arc::clone(&self.client)
    }
}
