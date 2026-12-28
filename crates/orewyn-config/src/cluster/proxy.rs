//! The settings of a proxy from the `[cluster]` table.

use std::path::PathBuf;

use super::{Cluster, ClusterFile, ExternalFile, Member};
use crate::config::forwarding::ForwardingMode;
use crate::config::settings::{ConfigError, value};

pub(super) fn proxy(
    table: &ClusterFile,
    member: Member,
    secret_file: &str,
) -> Result<Cluster, ConfigError> {
    if table.games.is_empty() {
        return Err(value("cluster.games", "a proxy needs a game instance"));
    }
    if table.external.keys().any(|n| table.games.contains_key(n)) {
        return Err(value(
            "cluster.external",
            "a name is in `cluster.games` too",
        ));
    }
    let known = |n: &String| table.games.contains_key(n) || table.external.contains_key(n);
    if !table.fallback.iter().all(known) {
        return Err(value(
            "cluster.fallback",
            "names no instance of the cluster",
        ));
    }
    let forwards = |e: &ExternalFile| e.forwarding == ForwardingMode::Velocity;
    if secret_file.is_empty() && table.external.values().any(forwards) {
        return Err(value("forwarding.secret-file", "must name a file"));
    }
    Ok(Cluster::Proxy {
        member,
        games: table.games.clone(),
        external: table.external.clone(),
        secret_file: PathBuf::from(secret_file),
        fallback: table.fallback.clone(),
        transfer_to: address(&table.transfer_to)?,
    })
}

/// The host and port of `cluster.transfer-to`, if it names one. The client
/// takes the two apart, so an IPv6 address comes without its brackets.
fn address(written: &str) -> Result<Option<(String, u16)>, ConfigError> {
    if written.is_empty() {
        return Ok(None);
    }
    let refused = || value("cluster.transfer-to", "must be a host and a port");
    let (host, port) = written.rsplit_once(':').ok_or_else(refused)?;
    let host = match host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        Some(inner) => inner,
        None if host.contains(':') => return Err(refused()),
        None => host,
    };
    let port = port.parse().ok().filter(|p| *p > 0).ok_or_else(refused)?;
    if host.is_empty() {
        return Err(refused());
    }
    Ok(Some((host.to_owned(), port)))
}
