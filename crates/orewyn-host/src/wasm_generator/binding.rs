//! What the instance does with its plugin generators once the plugins have loaded.

use std::sync::Arc;

use orewyn_shared::world::provider::OldChunks;

use crate::kernel::{KernelParts, SharedHandles};
use crate::model::world_storage::WorldStorage;
use crate::plugin::contracts::Registry;
use crate::plugin::host::BootError;

use super::WasmGenerator;

/// The worlds that waited for a spawn point of their generator, by ID.
pub(super) type WorldSpawn = (String, Option<(i32, i32, i32)>);
type Spawns = Vec<WorldSpawn>;

/// Binds each generator to its plugin, and asks for the spawn points that are still missing.
///
/// # Errors
///
/// When a plugin is not the provider that a world names.
pub(crate) fn bind_all(
    generators: &[Arc<WasmGenerator>],
    registry: &Registry,
    handles: &SharedHandles,
) -> Result<Spawns, BootError> {
    let mut spawns = Vec::new();
    for generator in generators {
        generator.bind(registry, handles)?;
        spawns.extend(generator.spawns());
    }
    Ok(spawns)
}

/// Gives the worlds the spawn points that the generators found, and the plugins the storage
/// that holds their old chunks.
pub(crate) fn prepare_worlds(
    parts: &mut KernelParts,
    spawns: &[WorldSpawn],
) -> Result<(), BootError> {
    for (id, found) in spawns {
        keep(parts, id, *found)?;
        let Some((x, y, z)) = *found else {
            continue;
        };
        let spawn = (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5);
        parts.worlds.set_spawn(id, spawn, [0.0; 2]);
        parts.commands.spawns.set(id, spawn, [0.0; 2]);
        for world in parts.world_set.worlds.iter_mut().filter(|w| w.id == *id) {
            world.spawn = spawn;
        }
    }
    for (id, world) in &parts.chunk_worlds {
        if let Some(storage) = &world.providers.storage {
            let storage: Arc<dyn OldChunks> = Arc::<dyn WorldStorage>::clone(storage);
            parts.worlds.set_old_chunks(id, storage);
        }
    }
    Ok(())
}

/// Keeps the seed and the spawn point of a world in its storage, which did not happen when
/// it opened.
fn keep(parts: &KernelParts, id: &str, spawn: Option<(i32, i32, i32)>) -> Result<(), BootError> {
    let Some(world) = parts.chunk_worlds.get(id) else {
        return Ok(());
    };
    let storage = world.providers.storage.as_ref();
    let Some(storage) = storage.filter(|_| !world.settings.read_only) else {
        return Ok(());
    };
    storage
        .world_ready(id, world.seed, spawn, &world.preset)
        .map_err(|e| BootError::Kernel(format!("world `{id}` could not keep its seed: {e}")))
}
