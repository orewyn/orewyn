//! The checks of `permissions.cluster-services`.

use crate::plugin::error::ManifestError;
use crate::plugin::manifest::{Manifest, Role};

/// A game plugin calls a contract of another plugin over the link: never one of the
/// host or of the platform, such as the storage of the service instance.
pub(super) fn services(
    m: &Manifest,
    invalid: &dyn Fn(String) -> ManifestError,
) -> Result<(), ManifestError> {
    let asked = &m.permissions.cluster_services;
    if !asked.is_empty() && !m.roles.contains(&Role::Game) {
        let needs = "permissions.cluster-services needs the role `game`: game instances call";
        return Err(invalid(needs.to_owned()));
    }
    let of_platform = |c: &str| c.starts_with("host:") || c.starts_with("orewyn:");
    if let Some(bad) = asked.iter().find(|c| of_platform(c) || !c.contains('/')) {
        return Err(invalid(format!(
            "permissions.cluster-services `{bad}` is not a contract of a plugin, \
             such as `acme:bank/api`"
        )));
    }
    Ok(())
}
