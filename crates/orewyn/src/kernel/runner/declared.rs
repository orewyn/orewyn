//! What a kernel needs before its state exists.

use crate::plugin::PluginId;
use std::collections::BTreeMap;

use crate::kernel::events::Catalog;
use crate::kernel::runner::KernelParts;

/// What the manifests of all plugins declare: the events and the components. The slots are
/// put in the order of their IDs first.
pub(super) fn declared(parts: &mut KernelParts) -> (Catalog, BTreeMap<PluginId, usize>) {
    parts.slots.sort_by_cached_key(|s| s.manifest.id.clone());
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

/// The workers that run plugin calls, one if the pool does not start, and the threads that make
/// chunks beside the ticks.
pub(super) fn pool(
    config: &crate::kernel::config::KernelConfig,
) -> crate::kernel::tick::pool::Pool {
    crate::kernel::tick::pool::Pool::new(config.workers)
        .unwrap_or_else(|e| {
            tracing::error!(
                exception.message = %e,
                "the worker pool did not start; running on one worker"
            );
            crate::kernel::tick::pool::Pool::single()
        })
        .with_beside(config.generation_threads)
}

/// The rank of each plugin, by its place in the list of the config.
pub(super) fn ranks(list: &[PluginId]) -> BTreeMap<PluginId, u32> {
    list.iter()
        .enumerate()
        .map(|(i, p)| (p.clone(), u32::try_from(i).unwrap_or(u32::MAX)))
        .collect()
}

/// The entities of the worlds, split into regions as the config says.
pub(super) fn partitions(
    config: &crate::kernel::config::KernelConfig,
) -> crate::kernel::partition::Partitions {
    crate::kernel::partition::Partitions::new(
        crate::kernel::region::Settings {
            buffer: config.merge_buffer,
            split_delay: config.split_delay,
        },
        config.simulation_distance,
    )
}
