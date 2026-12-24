//! What a kernel needs before its state exists.

use std::collections::BTreeMap;

use crate::kernel::events::Catalog;
use crate::kernel::kernel::KernelParts;

/// What the manifests of all plugins declare: the events and the components.
pub(super) fn declared(parts: &KernelParts) -> (Catalog, BTreeMap<crate::plugin::PluginId, usize>) {
    let manifests: Vec<&crate::plugin::Manifest> = parts
        .slots
        .iter()
        .map(|s| &s.manifest)
        .chain(parts.world_plugins.iter().map(|w| &w.manifest))
        .collect();
    (
        Catalog::build(manifests.iter().copied()),
        crate::kernel::pipeline::components::components(&manifests),
    )
}

/// The workers that run plugin calls; one if the pool does not start.
pub(super) fn pool(workers: usize) -> crate::kernel::tick::pool::Pool {
    crate::kernel::tick::pool::Pool::new(workers).unwrap_or_else(|e| {
        tracing::error!("the worker pool did not start: {e}; running on one worker");
        crate::kernel::tick::pool::Pool::single()
    })
}

/// The rank of each plugin, by its place in the list of the config.
pub(super) fn ranks(list: &[crate::plugin::PluginId]) -> BTreeMap<crate::plugin::PluginId, u32> {
    list.iter()
        .enumerate()
        .map(|(i, p)| (p.clone(), u32::try_from(i).unwrap_or(u32::MAX)))
        .collect()
}
