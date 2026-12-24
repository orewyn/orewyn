//! What a kernel needs before its state exists.

use std::collections::BTreeMap;

use crate::events::Catalog;
use crate::kernel::KernelParts;

/// What the manifests of all plugins declare: the events and the components.
pub(super) fn declared(parts: &KernelParts) -> (Catalog, BTreeMap<orewyn_plugin::PluginId, usize>) {
    let manifests: Vec<&orewyn_plugin::Manifest> = parts
        .slots
        .iter()
        .map(|s| &s.manifest)
        .chain(parts.world_plugins.iter().map(|w| &w.manifest))
        .collect();
    (
        Catalog::build(manifests.iter().copied()),
        crate::pipeline::components::components(&manifests),
    )
}

/// The workers that run plugin calls; one if the pool does not start.
pub(super) fn pool(workers: usize) -> crate::tick::pool::Pool {
    crate::tick::pool::Pool::new(workers).unwrap_or_else(|e| {
        tracing::error!("the worker pool did not start: {e}; running on one worker");
        crate::tick::pool::Pool::single()
    })
}

/// The rank of each plugin, by its place in the list of the config.
pub(super) fn ranks(list: &[orewyn_plugin::PluginId]) -> BTreeMap<orewyn_plugin::PluginId, u32> {
    list.iter()
        .enumerate()
        .map(|(i, p)| (p.clone(), u32::try_from(i).unwrap_or(u32::MAX)))
        .collect()
}

/// The entities of the worlds, split into regions as the config says.
pub(super) fn partitions(config: &crate::config::KernelConfig) -> crate::partition::Partitions {
    crate::partition::Partitions::new(
        crate::region::Settings {
            buffer: config.merge_buffer,
            split_delay: config.split_delay,
        },
        config.simulation_distance,
    )
}
