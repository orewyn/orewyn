//! Whose certificates a link accepts.

use std::sync::Arc;

use rustls::RootCertStore;
use rustls::client::WebPkiServerVerifier;
use rustls::crypto::{CryptoProvider, aws_lc_rs};
use rustls::pki_types::CertificateDer;
use rustls::server::WebPkiClientVerifier;
use rustls::server::danger::ClientCertVerifier;

use crate::net::link::error::LinkError;

/// The verification of the other side's certificate, for one cluster CA. The
/// dialer checks a listener with [`Trust::server`], the listener a dialer with
/// [`Trust::client`].
#[derive(Clone)]
pub struct Trust {
    pub(super) provider: Arc<CryptoProvider>,
    server: Arc<WebPkiServerVerifier>,
    client: Arc<dyn ClientCertVerifier>,
}

impl Trust {
    /// Trusts the certificates that lead to one of `roots`.
    ///
    /// # Errors
    ///
    /// Fails if `roots` is empty or one of them cannot be a CA.
    pub fn new(roots: Vec<CertificateDer<'_>>) -> Result<Self, LinkError> {
        let bad =
            |e: &dyn std::fmt::Display| LinkError::Certificate(format!("CA certificate: {e}"));
        let mut store = RootCertStore::empty();
        for root in roots {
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
        Ok(Self {
            provider,
            server,
            client,
        })
    }

    /// Checks the certificate of a listener.
    #[must_use]
    pub fn server(&self) -> Arc<WebPkiServerVerifier> {
        Arc::clone(&self.server)
    }

    /// Checks the certificate of a dialer.
    #[must_use]
    pub fn client(&self) -> Arc<dyn ClientCertVerifier> {
        Arc::clone(&self.client)
    }
}
