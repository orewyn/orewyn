//! Cluster certificates: one CA for each cluster and one certificate for each
//! instance, all with Ed25519 keys. Files in one directory: `ca.pem`,
//! `ca.key`, `<name>.pem`, `<name>.key`, and `crl.pem` once something is
//! revoked. Keys are readable by their owner only, and no file but `crl.pem`
//! is ever overwritten.

mod files;
mod revoke;

pub use revoke::revoke;

use orewyn_model::clock::Clock;
use std::path::Path;
use std::time::{Duration, SystemTime};

use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose,
};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, UnixTime};
use time::OffsetDateTime;

use crate::net::link::error::LinkError;
use crate::net::link::name::{InstanceName, Role, dns_name};
use crate::net::link::validity::CaDates;

/// The CA's name. Issuing reads it back from here, so it never changes.
const CA_NAME: &str = "orewyn cluster CA";
/// How long a CA is valid.
const CA_DAYS: u64 = 3650;
/// Clocks of a new cluster may differ a little.
const BACKDATE: Duration = Duration::from_hours(1);

fn bad(e: impl std::fmt::Display) -> LinkError {
    LinkError::Certificate(e.to_string())
}

fn params(
    common_name: &str,
    sans: Vec<String>,
    days: u64,
    now: SystemTime,
) -> Result<CertificateParams, LinkError> {
    let mut params = CertificateParams::new(sans).map_err(bad)?;
    params
        .distinguished_name
        .push(DnType::CommonName, common_name);
    let life = Duration::from_secs(days.clamp(1, CA_DAYS).saturating_mul(86_400));
    params.not_before = OffsetDateTime::from(now.checked_sub(BACKDATE).unwrap_or(now));
    params.not_after = OffsetDateTime::from(now.checked_add(life).unwrap_or(now));
    Ok(params)
}

fn ca_params(now: SystemTime) -> Result<CertificateParams, LinkError> {
    let mut ca = params(CA_NAME, Vec::new(), CA_DAYS, now)?;
    ca.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    ca.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    Ok(ca)
}

/// Makes the CA of a new cluster in `dir`, unless `dir` has one. Returns
/// whether it made one.
///
/// # Errors
///
/// Fails if the files cannot be written, or `dir` holds half a CA.
pub fn create_ca(dir: &Path, clock: &dyn Clock) -> Result<bool, LinkError> {
    let (cert, key) = (dir.join("ca.pem"), dir.join("ca.key"));
    if cert.exists() && key.exists() {
        return Ok(false);
    }
    let pair = KeyPair::generate_for(&rcgen::PKCS_ED25519).map_err(bad)?;
    let pem = ca_params(clock.wall())?
        .self_signed(&pair)
        .map_err(bad)?
        .pem();
    files::create(
        dir,
        &[("ca.key", &pair.serialize_pem())],
        &[("ca.pem", &pem)],
    )?;
    Ok(true)
}

/// Makes the certificate and key of one instance in `dir`, signed by the CA
/// there, valid for `days` (at most 3650) and never past the end of the CA.
///
/// # Errors
///
/// Fails if `dir` has no CA or one outside its dates, the instance has files
/// already or they cannot be written.
pub fn issue(
    dir: &Path,
    name: &InstanceName,
    role: Role,
    days: u64,
    clock: &dyn Clock,
) -> Result<(), LinkError> {
    if name.as_str() == "ca" {
        return Err(LinkError::Certificate("an instance cannot be `ca`".into()));
    }
    let read = |file: &str| {
        let path = dir.join(file);
        std::fs::read_to_string(&path).map_err(|e| bad(format!("{}: {e}", path.display())))
    };
    let ca_key = read("ca.key")?;
    let ca = CertificateDer::from_pem_slice(read("ca.pem")?.as_bytes()).map_err(bad)?;
    let ca = CaDates::of(&ca)?;
    let now = clock.wall();
    let since = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    ca.check(UnixTime::since_unix_epoch(since))
        .map_err(|why| LinkError::Certificate(why.to_owned()))?;
    let issuer = Issuer::new(ca_params(now)?, KeyPair::from_pem(&ca_key).map_err(bad)?);
    let mut leaf = params(name.as_str(), vec![dns_name(name, role)], days, now)?;
    leaf.not_after = leaf.not_after.min(ca.end());
    leaf.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    leaf.extended_key_usages = vec![
        ExtendedKeyUsagePurpose::ServerAuth,
        ExtendedKeyUsagePurpose::ClientAuth,
    ];
    let pair = KeyPair::generate_for(&rcgen::PKCS_ED25519).map_err(bad)?;
    let pem = leaf.signed_by(&pair, &issuer).map_err(bad)?.pem();
    files::create(
        dir,
        &[(&format!("{name}.key"), &pair.serialize_pem())],
        &[(&format!("{name}.pem"), &pem)],
    )
}
