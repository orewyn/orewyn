//! When a certificate counts. TLS checks the dates of the certificate that a
//! peer shows, but takes the CA as a name and a key, so the link checks the
//! dates of the CA itself.

use std::time::SystemTime;

use rustls::pki_types::CertificateDer;
use time::OffsetDateTime;
use x509_parser::parse_x509_certificate;

use crate::net::link::error::LinkError;

/// The dates of the cluster CA certificate, both counted as inside.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CaDates {
    not_before: OffsetDateTime,
    not_after: OffsetDateTime,
}

impl CaDates {
    pub(crate) fn of(ca: &CertificateDer<'_>) -> Result<Self, LinkError> {
        let bad =
            |e: &dyn std::fmt::Display| LinkError::Certificate(format!("CA certificate: {e}"));
        let (_, parsed) = parse_x509_certificate(ca).map_err(|e| bad(&e))?;
        let validity = parsed.validity();
        Ok(Self {
            not_before: validity.not_before.to_datetime(),
            not_after: validity.not_after.to_datetime(),
        })
    }

    /// The last moment at which the CA counts.
    pub(crate) const fn end(self) -> OffsetDateTime {
        self.not_after
    }

    /// Fails unless the CA counts now.
    pub(crate) fn check(self) -> Result<(), LinkError> {
        let now = OffsetDateTime::from(SystemTime::now());
        let refused = if now < self.not_before {
            "is not valid yet"
        } else if now > self.not_after {
            "has expired"
        } else {
            return Ok(());
        };
        Err(LinkError::Certificate(format!(
            "the cluster CA certificate {refused}"
        )))
    }
}
