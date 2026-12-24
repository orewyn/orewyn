//! The certificate of the management listener, from two PEM files.

use std::sync::Arc;

use anyhow::Context as _;
use crate::config::TlsFiles;
use rustls::ServerConfig;
use rustls::crypto::aws_lc_rs;
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio_rustls::TlsAcceptor;

pub(super) fn acceptor(files: &TlsFiles) -> anyhow::Result<TlsAcceptor> {
    let certificate = files.certificate.display();
    let chain: Vec<CertificateDer<'static>> = CertificateDer::pem_file_iter(&files.certificate)
        .and_then(Iterator::collect)
        .with_context(|| format!("reading management.tls-certificate from {certificate}"))?;
    let key = PrivateKeyDer::from_pem_file(&files.key)
        .with_context(|| format!("reading management.tls-key from {}", files.key.display()))?;
    let config = ServerConfig::builder_with_provider(Arc::new(aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .context("choosing TLS versions")?
        .with_no_client_auth()
        .with_single_cert(chain, key)
        .context("management.tls-certificate and management.tls-key do not fit together")?;
    Ok(TlsAcceptor::from(Arc::new(config)))
}
