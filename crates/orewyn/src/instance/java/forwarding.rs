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
mod tests {
    use super::*;
    use crate::edge::forwarding::sign;

    fn signed(s: &ForwardingSecret) -> Vec<u8> {
        sign(s, b"x")
    }

    #[test]
    fn the_variable_wins_and_the_file_is_trimmed() {
        let file = std::env::temp_dir().join(format!("orewyn-secret-{}", std::process::id()));
        std::fs::write(&file, "secret-from-file\n").unwrap();
        let want = |text: &str| signed(&ForwardingSecret::new(text).unwrap());
        let from_file = secret(None, &file).unwrap();
        let from_variable = secret(Some("secret-from-variable".into()), &file).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert_eq!(signed(&from_file), want("secret-from-file"));
        assert_eq!(signed(&from_variable), want("secret-from-variable"));
    }

    #[test]
    fn a_missing_or_short_secret_stops_the_start() {
        let missing = Path::new("/nonexistent/forwarding.secret");
        assert!(secret(None, missing).is_err());
        assert!(secret(Some("  \n".into()), missing).is_err());
        assert!(secret(Some("elevenbytes".into()), missing).is_err());
        assert!(secret(Some("twelve bytes".into()), missing).is_ok());
    }

    #[test]
    fn debug_hides_the_secret() {
        let s = ForwardingSecret::new("hunter2hunter2").unwrap();
        assert_eq!(format!("{s:?}"), "ForwardingSecret(..)");
    }
}
