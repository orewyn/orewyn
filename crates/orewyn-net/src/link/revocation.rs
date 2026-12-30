//! The revocation list of a cluster: an X.509 CRL in `crl.pem`, beside
//! `ca.pem`, signed by the CA
//! ([ADR-3275](../../../../docs/adr/ADR-3275-a-cluster-revocation-list.md)).

use std::collections::BTreeMap;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

use rustls::pki_types::CertificateDer;
use rustls::pki_types::CertificateRevocationListDer;
use rustls::pki_types::pem::PemObject as _;
use tokio::sync::watch;
use x509_parser::parse_x509_certificate;
use x509_parser::prelude::FromDer as _;
use x509_parser::revocation_list::CertificateRevocationList;

use crate::net::link::error::LinkError;

/// The file of the list.
pub(crate) const FILE: &str = "crl.pem";
/// A list over this is refused: some ten thousand revocations.
const MAX_BYTES: u64 = 1024 * 1024;

/// The certificates that the CA has taken back.
#[derive(Debug, Clone, Default)]
pub struct RevocationList {
    pub(crate) number: u64,
    /// Each revoked serial number and when it was revoked, in seconds since
    /// 1970.
    pub(crate) revoked: BTreeMap<Vec<u8>, i64>,
}

fn bad(e: impl std::fmt::Display) -> LinkError {
    LinkError::RevocationList(e.to_string())
}

impl RevocationList {
    /// Reads a list from PEM and checks that the CA of `ca`, the contents of
    /// `ca.pem`, signed it.
    ///
    /// # Errors
    ///
    /// Fails if `pem` is not one list or the CA did not sign it.
    pub fn from_pem(pem: &[u8], ca: &[u8]) -> Result<Self, LinkError> {
        let ca = CertificateDer::from_pem_slice(ca).map_err(bad)?;
        Self::checked(pem, &ca)
    }

    pub(crate) fn checked(pem: &[u8], ca: &CertificateDer<'_>) -> Result<Self, LinkError> {
        let der = CertificateRevocationListDer::from_pem_slice(pem).map_err(bad)?;
        let (rest, list) = CertificateRevocationList::from_der(&der).map_err(bad)?;
        if !rest.is_empty() {
            return Err(bad("bytes after the list"));
        }
        let (_, ca) = parse_x509_certificate(ca).map_err(bad)?;
        list.verify_signature(ca.public_key())
            .map_err(|e| bad(format!("the cluster CA did not sign it: {e}")))?;
        let number = list
            .crl_number()
            .and_then(|number| u64::try_from(number).ok())
            .ok_or_else(|| bad("it has no number"))?;
        let revoked = list
            .iter_revoked_certificates()
            .map(|c| (c.serial().to_bytes_be(), c.revocation_date.timestamp()))
            .collect();
        Ok(Self { number, revoked })
    }

    /// Reads the list in the file `path`; `None` when there is no such file.
    pub(crate) fn read(path: &Path, ca: &CertificateDer<'_>) -> Result<Option<Self>, LinkError> {
        let at = |e: &dyn std::fmt::Display| bad(format!("{}: {e}", path.display()));
        // A link that leads nowhere is a list that cannot be read, not none.
        match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(at(&e)),
            Ok(_) => {}
        }
        let mut pem = Vec::new();
        std::fs::File::open(path)
            .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut pem))
            .map_err(|e| at(&e))?;
        if pem.len() as u64 > MAX_BYTES {
            return Err(at(&"it is over 1 MiB"));
        }
        Self::checked(&pem, ca).map(Some).map_err(|e| match e {
            LinkError::RevocationList(why) => at(&why),
            other => other,
        })
    }

    /// Whether the certificate with `serial` is revoked.
    pub(crate) fn revokes(&self, serial: &[u8]) -> bool {
        self.revoked.contains_key(serial)
    }
}

/// The list that an instance holds now, which the verifiers and the open links
/// ask. It only grows while the instance runs.
#[derive(Debug)]
pub(crate) struct Revocations {
    source: Option<(PathBuf, CertificateDer<'static>)>,
    current: watch::Sender<RevocationList>,
}

impl Revocations {
    /// Nothing revoked, and no file to read again.
    pub(crate) fn none() -> Arc<Self> {
        Arc::new(Self {
            source: None,
            current: watch::Sender::default(),
        })
    }

    /// The list of `crl.pem` in `dir`, for the CA `ca`.
    pub(crate) fn load(dir: &Path, ca: CertificateDer<'static>) -> Result<Arc<Self>, LinkError> {
        let path = dir.join(FILE);
        let list = RevocationList::read(&path, &ca)?.unwrap_or_default();
        Ok(Arc::new(Self {
            source: Some((path, ca)),
            current: watch::Sender::new(list),
        }))
    }

    pub(crate) fn revokes(&self, serial: &[u8]) -> bool {
        self.current.borrow().revokes(serial)
    }

    /// Revokes `serial` and wakes no one: what a waiter that is not woken yet
    /// sees.
    #[cfg(test)]
    pub(crate) fn revoke_unannounced(&self, serial: &[u8]) {
        self.current.send_if_modified(|held| {
            held.revoked.insert(serial.to_vec(), 0);
            false
        });
    }

    /// Ends when `serial` is revoked.
    pub(crate) async fn revoked(&self, serial: &[u8]) {
        let mut changes = self.current.subscribe();
        // The sender lives as long as `self`, so this cannot fail.
        let _ = changes.wait_for(|list| list.revokes(serial)).await;
    }

    /// Reads the file again and adds what it revokes. A list that lacks
    /// revocations of the list in use takes none back.
    fn reload(&self) -> Result<(), LinkError> {
        let Some((path, ca)) = &self.source else {
            return Ok(());
        };
        let Some(new) = RevocationList::read(path, ca)? else {
            if self.current.borrow().revoked.is_empty() {
                return Ok(());
            }
            return Err(bad(format!("{}: the file is gone", path.display())));
        };
        let mut lacks = false;
        self.current.send_if_modified(|held| {
            lacks = held.revoked.keys().any(|serial| !new.revokes(serial));
            let before = held.revoked.len();
            for (serial, when) in &new.revoked {
                held.revoked.entry(serial.clone()).or_insert(*when);
            }
            held.number = held.number.max(new.number);
            held.revoked.len() > before
        });
        if lacks {
            return Err(bad(format!(
                "{}: it lacks revocations of the list in use",
                path.display()
            )));
        }
        Ok(())
    }
}

/// Reads the list again every `every`, until nothing uses it. A list that
/// cannot be used changes nothing, and is logged once until it changes.
pub(crate) async fn follow(revocations: Weak<Revocations>, every: Duration) {
    let mut last = None;
    loop {
        orewyn_model::clock::sleep(every).await;
        let Some(held) = revocations.upgrade() else {
            return;
        };
        let read = tokio::task::spawn_blocking(move || held.reload()).await;
        let failed = match read {
            Ok(Ok(())) => None,
            Ok(Err(e)) => Some(e.to_string()),
            Err(e) => Some(e.to_string()),
        };
        if let Some(why) = failed.as_ref().filter(|why| last.as_ref() != Some(*why)) {
            tracing::warn!(exception.message = %why, "revocation list not taken");
        }
        last = failed;
    }
}
