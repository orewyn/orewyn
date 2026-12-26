//! The warnings for a file that holds a secret and that other users can read, and for
//! the key of the cluster's CA on an instance.

use std::path::PathBuf;

use crate::config::{Cluster, Config, Member};

/// Warns of each such file that the config names, the config file included.
/// A group may read them: an admin can give the secrets to one on purpose.
/// The CA's key signs certificates and no instance reads it, so it is warned of
/// whatever its mode.
pub fn warn_readable_secrets(config: &Config) {
    // ponytail: Unix modes only; read the access list on Windows when Windows
    // hosting needs it.
    if let Some(ca_key) = ca_key(config).filter(|key| key.exists()) {
        tracing::warn!(
            file.path = %ca_key.display(),
            "the key of the cluster CA is on this instance; keep it off the instances"
        );
    }
    #[cfg(unix)]
    for path in paths(config) {
        use std::os::unix::fs::PermissionsExt as _;

        // A file that is missing stops the start where it is read.
        let others_read =
            std::fs::metadata(&path).is_ok_and(|file| file.permissions().mode() & 0o004 != 0);
        if others_read {
            tracing::warn!(
                file.path = %path.display(),
                "a file that holds a secret is readable by other users; set its mode to 0600"
            );
        }
    }
    #[cfg(not(unix))]
    let _ = config;
}

/// Who this instance is in its cluster, if it is in one.
const fn member(config: &Config) -> Option<&Member> {
    match &config.cluster {
        Cluster::Standalone => None,
        Cluster::Proxy { member, .. }
        | Cluster::Game { member, .. }
        | Cluster::Service { member, .. } => Some(member),
    }
}

fn ca_key(config: &Config) -> Option<PathBuf> {
    member(config).map(|m| m.certificates.join("ca.key"))
}

#[cfg(unix)]
fn paths(config: &Config) -> impl Iterator<Item = PathBuf> {
    use std::path::Path;

    use crate::config::{Forwarding, ForwardingMode};

    let own = config.source.as_deref().filter(|_| config.holds_secrets);
    let forwarding = match &config.forwarding {
        Forwarding::Velocity { secret_file } => Some(secret_file.as_path()),
        Forwarding::None => None,
    };
    let external = match &config.cluster {
        Cluster::Proxy {
            external,
            secret_file,
            ..
        } if external
            .values()
            .any(|e| e.forwarding != ForwardingMode::None) =>
        {
            Some(secret_file.as_path())
        }
        _ => None,
    };
    let management = config.management.as_ref();
    let secret = management.and_then(|m| m.secret_file.as_deref());
    let key = management.and_then(|m| m.tls.as_ref().map(|tls| tls.key.as_path()));
    let link = member(config).map(|m| m.certificates.join(format!("{}.key", m.name)));
    [own, forwarding, external, secret, key]
        .into_iter()
        .flatten()
        .map(Path::to_path_buf)
        .chain(link)
}
