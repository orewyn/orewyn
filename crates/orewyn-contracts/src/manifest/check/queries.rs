//! The checks of the `[queries]` table.

use crate::plugin::error::ManifestError;
use crate::plugin::events::{HOST_COMPONENTS, PLAYERS_READ};
use crate::plugin::manifest::{Manifest, Query};
use crate::plugin::permissions::WRITE_PREFIX;

pub(super) fn check(
    m: &Manifest,
    invalid: &dyn Fn(String) -> ManifestError,
) -> Result<(), ManifestError> {
    for (name, q) in &m.queries {
        if q.read.is_empty() && q.write.is_empty() && q.with.is_empty() {
            return Err(invalid(format!(
                "query `{name}` reads, writes or filters nothing"
            )));
        }
        components_named(m, name, q, invalid)?;
        if let Some(c) = q.read_versions.keys().find(|c| !q.read.contains(c)) {
            return Err(invalid(format!(
                "query `{name}` gives a version for {c}, which it does not read"
            )));
        }
        writes(m, name, q, invalid)?;
    }
    Ok(())
}

/// Checks the host components that a query reads or filters by.
fn components_named(
    m: &Manifest,
    name: &str,
    q: &Query,
    invalid: &dyn Fn(String) -> ManifestError,
) -> Result<(), ManifestError> {
    for c in q.read.iter().chain(&q.with).chain(&q.without) {
        let host = c.starts_with("host:");
        if host && !HOST_COMPONENTS.iter().any(|(h, _)| h == c) {
            return Err(invalid(format!(
                "query `{name}`: {c} is not a host component"
            )));
        }
        if c.starts_with("host:player/") && !m.permissions.request.contains(PLAYERS_READ) {
            return Err(invalid(format!(
                "query `{name}` reads {c}, which needs the permission {PLAYERS_READ}"
            )));
        }
    }
    Ok(())
}

/// Checks that a query writes only what the plugin may write.
fn writes(
    m: &Manifest,
    name: &str,
    q: &Query,
    invalid: &dyn Fn(String) -> ManifestError,
) -> Result<(), ManifestError> {
    for c in &q.write {
        if c.starts_with("host:") {
            return Err(invalid(format!(
                "query `{name}` writes {c}; the host owns host components"
            )));
        }
        let grant = format!("{WRITE_PREFIX}{c}");
        if !m.components.contains_key(c) && !m.permissions.request.contains(&grant) {
            return Err(invalid(format!(
                "query `{name}` writes {c}, which the plugin does not define; \
                 ask for the permission {grant} and have the admin approve it"
            )));
        }
    }
    Ok(())
}
