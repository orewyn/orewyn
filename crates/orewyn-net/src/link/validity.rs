//! The dates of the cluster CA. webpki takes a CA as a name and a key, so it
//! checks the dates of the certificate that a peer shows, and not of the CA.

use rustls::pki_types::{CertificateDer, UnixTime};
use time::OffsetDateTime;
use x509_parser::parse_x509_certificate;

use crate::net::link::error::LinkError;

/// When a CA certificate counts, both ends included.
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

    /// Why the CA does not count at `now`, if it does not.
    pub(crate) fn check(self, now: UnixTime) -> Result<(), &'static str> {
        let now = i64::try_from(now.as_secs()).unwrap_or(i64::MAX);
        if now < self.not_before.unix_timestamp() {
            Err("the cluster CA certificate is not valid yet")
        } else if now > self.not_after.unix_timestamp() {
            Err("the cluster CA certificate has expired")
        } else {
            Ok(())
        }
    }
}
