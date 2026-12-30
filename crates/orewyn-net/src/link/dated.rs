//! The webpki verifiers, which also refuse a peer while a CA is outside its
//! dates, and a peer whose certificate is revoked.

use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{CertificateError, DigitallySignedStruct, DistinguishedName, Error, SignatureScheme};

use crate::net::link::name::serial_of;
use crate::net::link::revocation::Revocations;
use crate::net::link::validity::CaDates;

/// The verifier `inner`, for CAs with the dates `cas` and the revocations
/// of the cluster.
#[derive(Debug)]
pub(super) struct Dated<V: ?Sized> {
    pub(super) cas: Arc<[CaDates]>,
    pub(super) inner: Arc<V>,
    pub(super) revocations: Arc<Revocations>,
}

impl<V: ?Sized> Dated<V> {
    fn check(&self, now: UnixTime) -> Result<(), Error> {
        self.cas
            .iter()
            .try_for_each(|ca| ca.check(now))
            .map_err(|why| Error::General(why.to_owned()))
    }

    /// Refuses a revoked certificate. `leaf` has passed `inner`, and a CA of a
    /// cluster signs no other CA, so no certificate between can be revoked.
    fn check_revocation(&self, leaf: &CertificateDer<'_>) -> Result<(), Error> {
        let serial = serial_of(leaf).map_err(|e| Error::General(e.to_string()))?;
        if self.revocations.revokes(&serial) {
            return Err(Error::InvalidCertificate(CertificateError::Revoked));
        }
        Ok(())
    }
}

impl<V: ServerCertVerifier + ?Sized> ServerCertVerifier for Dated<V> {
    fn verify_server_cert(
        &self,
        leaf: &CertificateDer<'_>,
        between: &[CertificateDer<'_>],
        name: &ServerName<'_>,
        ocsp: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, Error> {
        self.check(now)?;
        let verified = self
            .inner
            .verify_server_cert(leaf, between, name, ocsp, now)?;
        self.check_revocation(leaf)?;
        Ok(verified)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.inner.verify_tls12_signature(message, cert, signed)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.inner.verify_tls13_signature(message, cert, signed)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

impl<V: ClientCertVerifier + ?Sized> ClientCertVerifier for Dated<V> {
    fn offer_client_auth(&self) -> bool {
        self.inner.offer_client_auth()
    }

    fn client_auth_mandatory(&self) -> bool {
        self.inner.client_auth_mandatory()
    }

    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        self.inner.root_hint_subjects()
    }

    fn verify_client_cert(
        &self,
        leaf: &CertificateDer<'_>,
        between: &[CertificateDer<'_>],
        now: UnixTime,
    ) -> Result<ClientCertVerified, Error> {
        self.check(now)?;
        let verified = self.inner.verify_client_cert(leaf, between, now)?;
        self.check_revocation(leaf)?;
        Ok(verified)
    }

    // copy: each of the two TLS traits asks for the signature checks itself
    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.inner.verify_tls12_signature(message, cert, signed)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        signed: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, Error> {
        self.inner.verify_tls13_signature(message, cert, signed)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}
