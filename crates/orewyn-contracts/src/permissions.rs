//! Permission approval: the admin approves each permission a manifest asks for.

use std::collections::{BTreeMap, BTreeSet};

use crate::plugin::id::PluginId;
use crate::plugin::manifest::Manifest;

/// The permission to write a component that another plugin defines is
/// this prefix and the component ID. It is the admin's write grant.
pub const WRITE_PREFIX: &str = "host:components/write:";

/// What the admin approved for each plugin, from the config.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Approvals(pub BTreeMap<PluginId, BTreeSet<String>>);

impl Approvals {
    /// Whether the plugin has the permission approved.
    #[must_use]
    pub fn has(&self, id: &PluginId, permission: &str) -> bool {
        self.0.get(id).is_some_and(|s| s.contains(permission))
    }
}

/// The permissions and cluster services that the manifest asks for and the admin has
/// not approved. A cluster service is approved under its contract's name.
#[must_use]
pub fn missing_approvals(manifest: &Manifest, approvals: &Approvals) -> Vec<String> {
    let asked = &manifest.permissions;
    asked
        .request
        .iter()
        .chain(&asked.cluster_services)
        .filter(|p| !approvals.has(&manifest.id, p))
        .cloned()
        .collect()
}
