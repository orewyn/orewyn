//! Taking one certificate back: it goes on the list in `crl.pem`, and its
//! files move aside, so that a new certificate can be made for the name.

use std::path::Path;
use std::time::{Duration, SystemTime};

use orewyn_model::clock::Clock;
use rcgen::{
    CertificateRevocationListParams, Issuer, KeyIdMethod, KeyPair, RevokedCertParams, SerialNumber,
};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, UnixTime};
use time::OffsetDateTime;

use super::{bad, ca_params, files};
use crate::net::link::error::LinkError;
use crate::net::link::name::{InstanceName, serial_of};
use crate::net::link::revocation::{FILE, RevocationList};
use crate::net::link::validity::CaDates;

/// Revokes the certificate `<name>.pem` in `dir` with the CA key there: writes
/// `crl.pem` with it and all that was revoked before, then renames the
/// certificate and key of the instance. Copy `crl.pem` to every instance.
///
/// # Errors
///
/// Fails if `dir` has no CA within its dates or no certificate of `name`, if
/// its `crl.pem` cannot be used, or the files cannot be written.
pub fn revoke(dir: &Path, name: &InstanceName, clock: &dyn Clock) -> Result<(), LinkError> {
    let read = |file: &str| {
        let path = dir.join(file);
        std::fs::read_to_string(&path).map_err(|e| bad(format!("{}: {e}", path.display())))
    };
    let certificate =
        |file: &str| CertificateDer::from_pem_slice(read(file)?.as_bytes()).map_err(bad);
    let ca = certificate("ca.pem")?;
    let key = KeyPair::from_pem(&read("ca.key")?).map_err(bad)?;
    let serial = serial_of(&certificate(&format!("{name}.pem"))?)?;
    let now = clock.wall();
    let dates = CaDates::of(&ca)?;
    let since = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default();
    dates
        .check(UnixTime::since_unix_epoch(since))
        .map_err(|why| LinkError::Certificate(why.to_owned()))?;
    // Before the read, so that no other run's revocation is written over.
    let crl = files::Rewrite::of(dir.join(FILE))?;
    let mut list = RevocationList::read(&dir.join(FILE), &ca)?.unwrap_or_default();
    let at = i64::try_from(since.as_secs()).unwrap_or(i64::MAX);
    list.revoked.entry(serial.clone()).or_insert(at);
    let pem = sign(&list, &Issuer::new(ca_params(now)?, key), now, dates)?;
    // A key that is not of this CA would make a list that no instance takes.
    RevocationList::checked(pem.as_bytes(), &ca)?;
    crl.write(&pem)?;
    let first = serial
        .iter()
        .take(4)
        .fold(0_u64, |mark, byte| (mark << 8) | u64::from(*byte));
    let mark = format!("{first:08x}");
    for extension in ["pem", "key"] {
        let from = dir.join(format!("{name}.{extension}"));
        let to = dir.join(format!("{name}.revoked-{mark}.{extension}"));
        match std::fs::rename(&from, &to) {
            // The key stays on the instance in some setups.
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(bad(format!("{}: {e}", from.display())));
            }
            _ => {}
        }
    }
    Ok(())
}

/// The list in PEM, one number higher, good until the CA ends.
fn sign(
    list: &RevocationList,
    issuer: &Issuer<'_, KeyPair>,
    now: SystemTime,
    ca: CaDates,
) -> Result<String, LinkError> {
    let revoked_certs = list
        .revoked
        .iter()
        .map(|(serial, &at)| {
            let at = SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(at).unwrap_or(0));
            RevokedCertParams {
                serial_number: SerialNumber::from_slice(serial),
                revocation_time: OffsetDateTime::from(at),
                reason_code: None,
                invalidity_date: None,
            }
        })
        .collect();
    CertificateRevocationListParams {
        this_update: OffsetDateTime::from(now),
        next_update: ca.end(),
        crl_number: SerialNumber::from(list.number.saturating_add(1)),
        issuing_distribution_point: None,
        revoked_certs,
        key_identifier_method: KeyIdMethod::Sha256,
    }
    .signed_by(issuer)
    .and_then(|list| list.pem())
    .map_err(bad)
}
