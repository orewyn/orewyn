//! The warning for a file that holds a secret and that other users can read:
//! those that the config names, the cluster keys and the cluster databases.

use crate::config::Config;

/// Warns of each such file of the instance, the config file included.
/// A group may read them: an admin can give the secrets to one on purpose.
pub fn warn_readable_secrets(config: &Config) {
    // ponytail: Unix modes only; read the access list on Windows when Windows
    // hosting needs it.
    #[cfg(unix)]
    for path in &paths(config) {
        use std::os::unix::fs::PermissionsExt as _;

        // A file that is missing stops the start where it is read.
        let others_read =
            std::fs::metadata(path).is_ok_and(|file| file.permissions().mode() & 0o004 != 0);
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

#[cfg(unix)]
fn paths(config: &Config) -> Vec<std::path::PathBuf> {
    use crate::config::{Cluster, Forwarding, ForwardingMode, Member};

    let own = config.source.clone().filter(|_| config.holds_secrets);
    let forwarding = match &config.forwarding {
        Forwarding::Velocity { secret_file } => Some(secret_file.clone()),
        Forwarding::None => None,
    };
    let management = config.management.as_ref();
    let secret = management.and_then(|m| m.secret_file.clone());
    let key = management.and_then(|m| m.tls.as_ref().map(|tls| tls.key.clone()));
    let mut paths: Vec<_> = [own, forwarding, secret, key]
        .into_iter()
        .flatten()
        .collect();
    // The key of the instance, and that of the CA if an admin left it beside it.
    let mut keys = |member: &Member| {
        let names = [format!("{}.key", member.name), "ca.key".to_owned()];
        paths.extend(names.map(|name| member.certificates.join(name)));
    };
    match &config.cluster {
        Cluster::Standalone => {}
        Cluster::Proxy {
            member,
            external,
            secret_file,
            ..
        } => {
            keys(member);
            if external
                .values()
                .any(|e| e.forwarding != ForwardingMode::None)
            {
                paths.push(secret_file.clone());
            }
        }
        Cluster::Game { member, outbox, .. } => {
            keys(member);
            paths.push(outbox.clone());
        }
        Cluster::Service { member, .. } => {
            keys(member);
            paths.push(config.service.path.clone());
        }
    }
    paths
}
