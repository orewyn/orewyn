//! The secret of Velocity forwarding, from the environment or a file. It is
//! never logged: errors name where it was looked for, not what was there.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::Path;

use crate::config::{ExternalFile, ForwardingMode};
use crate::edge::Target;
use crate::edge::forwarding::ForwardingSecret;
use crate::instance::redact;
use anyhow::Context as _;

/// Wins over `forwarding.secret-file`.
pub(crate) const SECRET_VARIABLE: &str = "OREWYN_FORWARDING_SECRET";

/// The secret: `variable` if it is set, or the content of `file`. Spaces and
/// line ends around it are not part of it.
pub(crate) fn secret(variable: Option<OsString>, file: &Path) -> anyhow::Result<ForwardingSecret> {
    let (bytes, from) = match variable {
        Some(value) => (value.into_encoded_bytes(), SECRET_VARIABLE.to_owned()),
        None => (
            std::fs::read(file).with_context(|| {
                format!(
                    "forwarding is on and {SECRET_VARIABLE} is not set: reading the secret from {}",
                    file.display()
                )
            })?,
            file.display().to_string(),
        ),
    };
    let bytes = bytes.trim_ascii();
    redact::protect(&String::from_utf8_lossy(bytes));
    ForwardingSecret::new(bytes).with_context(|| {
        let min = ForwardingSecret::MIN_LEN;
        format!("the forwarding secret in {from} needs at least {min} bytes")
    })
}

/// The external instances of a proxy, with the secret for those that take
/// forwarding. It is read only if one does.
pub(crate) fn external(
    external: &BTreeMap<String, ExternalFile>,
    secret_file: &Path,
) -> anyhow::Result<BTreeMap<String, Target>> {
    let mut read = None;
    let mut targets = BTreeMap::new();
    for (name, instance) in external {
        let forwarding = match instance.forwarding {
            ForwardingMode::None => None,
            ForwardingMode::Velocity => {
                if read.is_none() {
                    read = Some(secret(std::env::var_os(SECRET_VARIABLE), secret_file)?);
                }
                read.clone()
            }
        };
        let target = Target {
            address: instance.address.clone(),
            forwarding,
        };
        targets.insert(name.clone(), target);
    }
    Ok(targets)
}

#[cfg(test)]
mod tests;
