//! The warning for a file that holds a secret and that other users can read:
//! those that the config names, the cluster keys and the cluster databases. Also the
//! warning for the key of the cluster's CA on an instance.

use std::path::PathBuf;

use crate::config::{Cluster, Config};

/// Warns of each such file of the instance, the config file included.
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

/// Where an admin would leave the key of the CA, on an instance of a cluster.
fn ca_key(config: &Config) -> Option<PathBuf> {
    match &config.cluster {
        Cluster::Standalone => None,
        Cluster::Proxy { member, .. }
        | Cluster::Game { member, .. }
        | Cluster::Service { member, .. } => Some(member.certificates.join("ca.key")),
    }
}

#[cfg(unix)]
fn paths(config: &Config) -> Vec<PathBuf> {
    use crate::config::{Forwarding, ForwardingMode, Member};

    let own = config.source.clone().filter(|_| config.holds_secrets);
    let forwarding = match &config.forwarding {
        Forwarding::Velocity { secret_file } => Some(secret_file.clone()),
        Forwarding::None => None,
    };
    let management = config.management.as_ref();
    let secret = management.and_then(|m| m.secret_file.clone());
    let key = management.and_then(|m| m.tls.as_ref().map(|tls| tls.key.clone()));
    let properties = config.server_properties.as_ref();
    let properties = properties.filter(|p| p.secret).map(|p| p.path.clone());
    let mut paths: Vec<_> = [own, properties, forwarding, secret, key]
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
