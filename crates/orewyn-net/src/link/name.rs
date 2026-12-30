//! Who an instance is: its name and role, as its certificate states them.

use std::fmt;
use std::str::FromStr;

use rustls::pki_types::CertificateDer;

use crate::net::link::error::LinkError;

/// The last label of the DNS name in every cluster certificate.
const SUFFIX: &str = "orewyn";

/// The name of an instance: 1 to 63 of `a-z`, `0-9` and `-`, not starting or
/// ending with `-`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct InstanceName(String);

/// Not an instance name.
#[derive(Debug, thiserror::Error)]
#[error("{0:?} is not an instance name: use 1 to 63 of a-z, 0-9 and '-', not at either end")]
pub struct NameError(String);

impl InstanceName {
    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl FromStr for InstanceName {
    type Err = NameError;

    fn from_str(s: &str) -> Result<Self, NameError> {
        let ok = (1..=63).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !s.starts_with('-')
            && !s.ends_with('-');
        if ok {
            Ok(Self(s.to_owned()))
        } else {
            Err(NameError(s.to_owned()))
        }
    }
}

impl fmt::Display for InstanceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What an instance does in the cluster.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Role {
    /// A proxy instance: holds client connections.
    Proxy,
    /// A game instance: runs worlds and plugins.
    Game,
    /// A service instance: keeps the data that the cluster shares.
    Service,
}

impl Role {
    /// The role as it appears in certificates.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Proxy => "proxy",
            Self::Game => "game",
            Self::Service => "service",
        }
    }
}

/// The DNS name that a certificate carries: `<name>.<role>.orewyn`.
pub(crate) fn dns_name(name: &InstanceName, role: Role) -> String {
    format!("{name}.{}.{SUFFIX}", role.as_str())
}

/// The serial number of `cert`, by which a revocation list names it.
pub(crate) fn serial_of(cert: &CertificateDer<'_>) -> Result<Vec<u8>, LinkError> {
    let (_, parsed) = x509_parser::parse_x509_certificate(cert)
        .map_err(|e| LinkError::PeerRefused(format!("unreadable certificate: {e}")))?;
    Ok(parsed.tbs_certificate.serial.to_bytes_be())
}

fn parse_dns_name(dns: &str) -> Option<(InstanceName, Role)> {
    let mut labels = dns.split('.');
    let (name, role, suffix) = (labels.next()?, labels.next()?, labels.next()?);
    let role = [Role::Proxy, Role::Game, Role::Service]
        .into_iter()
        .find(|r| r.as_str() == role)?;
    (suffix == SUFFIX && labels.next().is_none()).then_some((name.parse().ok()?, role))
}

/// The instance at the other end of a link, as its verified certificate
/// states it.
#[derive(Debug, Clone)]
pub struct Peer {
    /// The instance name.
    pub name: InstanceName,
    /// The instance role.
    pub role: Role,
    pub(crate) certificate: CertificateDer<'static>,
    pub(crate) serial: Vec<u8>,
}

impl Peer {
    /// Reads the name and role. The caller has verified the chain already.
    pub(crate) fn from_certificate(cert: &CertificateDer<'_>) -> Result<Self, LinkError> {
        let parsed = webpki::EndEntityCert::try_from(cert)
            .map_err(|e| LinkError::PeerRefused(format!("unreadable certificate: {e}")))?;
        let mut names = parsed.valid_dns_names();
        let found = names
            .next()
            .and_then(parse_dns_name)
            .filter(|_| names.next().is_none());
        let (name, role) = found.ok_or_else(|| {
            LinkError::PeerRefused("the certificate does not name one instance".to_owned())
        })?;
        Ok(Self {
            name,
            role,
            serial: serial_of(cert)?,
            certificate: cert.clone().into_owned(),
        })
    }
}
