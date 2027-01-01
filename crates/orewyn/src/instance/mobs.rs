//! The mobs of each world, by its `mobs` key: a plugin that provides `orewyn:mobs/api`.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::config::{Config, FALLOW_MOBS};
use crate::kernel::ChunkWorld;
use crate::plugin::host::WasmMobs;

/// Gives each world the mobs that it names. Returns the plugins among them, each with one of
/// its worlds, for the host to bind.
pub(crate) fn add<'a>(
    worlds: impl Iterator<Item = (&'a String, &'a mut ChunkWorld)>,
    config: &Config,
) -> anyhow::Result<Vec<(Arc<WasmMobs>, String)>> {
    let mut plugins: BTreeMap<&str, (Arc<WasmMobs>, String)> = BTreeMap::new();
    for (id, world) in worlds {
        let named = config.worlds.worlds.iter().find(|w| w.id == *id);
        let Some(provider) = named.and_then(|w| w.mobs.as_deref()) else {
            continue;
        };
        // The core had mobs of its own under this ID before
        // ([ADR-1536](../../../docs/adr/ADR-1536-plugins-alone-run-the-mobs.md)).
        anyhow::ensure!(
            provider != "vanilla:mobs",
            "world `{id}` has `mobs = \"vanilla:mobs\"`, which Orewyn no longer has: install \
             the plugin `{FALLOW_MOBS}` and name it instead"
        );
        let (mobs, _) = plugins
            .entry(provider)
            .or_insert_with(|| (WasmMobs::new(provider), id.clone()));
        world.providers.mobs = Some(Arc::<WasmMobs>::clone(mobs));
    }
    Ok(plugins.into_values().collect())
}
