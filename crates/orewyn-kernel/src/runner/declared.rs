//! What a kernel needs before its state exists.

use orewyn_contracts::PluginId;
use std::collections::BTreeMap;

use crate::kernel::events::Catalog;
use crate::kernel::runner::KernelParts;

/// The events that this instance knows. The slots are put in the order of their IDs first,
/// which is their place in the schedule.
pub(super) fn declared(parts: &mut KernelParts) -> Catalog {
    parts.slots.sort_by_cached_key(|s| s.manifest.id.clone());
    Catalog::build(parts.slots.iter().map(|s| &*s.manifest))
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
        .with_plugin_threads(config.plugin_threads)
        .sharing_small(config.share_small_phases)
}

/// The rank of each plugin, by its place in the list of the config.
pub(super) fn ranks(list: &[PluginId]) -> BTreeMap<PluginId, u32> {
    list.iter()
        .enumerate()
        .map(|(i, p)| (p.clone(), u32::try_from(i).unwrap_or(u32::MAX)))
        .collect()
}
