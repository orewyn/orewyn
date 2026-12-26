//! The mobs of each world, by its `mobs` key: `vanilla:mobs`, or a plugin that provides
//! `orewyn:mobs/api`.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::mobs::NativeMobs;

use crate::config::Config;
use crate::kernel::ChunkWorld;
use crate::plugin::host::WasmMobs;
use crate::plugin::{Part, PluginId, Toggles};
use crate::vanilla::mobs::VanillaMobs;

/// The vanilla mobs that `[plugins]` leaves on
/// ([ADR-0240](../../../docs/adr/ADR-0240-the-vanilla-mobs-are-a-native-module.md)).
fn vanilla(config: &Config) -> anyhow::Result<Arc<dyn NativeMobs>> {
    let toggles = Toggles::new(config.plugins.toggles.iter().map(|(k, v)| (k.as_str(), *v)))?;
    let group: PluginId = Part::Mobs.id().parse()?;
    let mut on = Vec::new();
    for name in crate::vanilla::mobs::names() {
        if toggles.enabled_in(&format!("vanilla:mobs/{name}").parse()?, &group) {
            on.push(name);
        }
    }
    Ok(Arc::new(VanillaMobs::new(|name| on.contains(&name))))
}

/// Gives each world the mobs that it names. Returns those that are plugins, each with one of
/// its worlds, for the host to bind.
pub(crate) fn add<'a>(
    worlds: impl Iterator<Item = (&'a String, &'a mut ChunkWorld)>,
    config: &Config,
) -> anyhow::Result<Vec<(Arc<WasmMobs>, String)>> {
    let native = vanilla(config)?;
    let mut plugins: BTreeMap<&str, (Arc<WasmMobs>, String)> = BTreeMap::new();
    for (id, world) in worlds {
        let named = config.worlds.worlds.iter().find(|w| w.id == *id);
        let Some(provider) = named.and_then(|w| w.mobs.as_deref()) else {
            continue;
        };
        world.providers.mobs = Some(if provider == Part::Mobs.id() {
            Arc::clone(&native)
        } else {
            let (mobs, _) = plugins
                .entry(provider)
                .or_insert_with(|| (WasmMobs::new(provider), id.clone()));
            Arc::<WasmMobs>::clone(mobs)
        });
    }
    Ok(plugins.into_values().collect())
}
