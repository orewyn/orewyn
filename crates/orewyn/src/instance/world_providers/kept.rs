//! What a stored world keeps when the config names no world.

use std::path::Path;

use orewyn_shared::world::Preset;
use orewyn_shared::world::provider::WorldCtx;

use crate::config::{Config, FALLOW_GENERATOR, WorldDef};
use crate::kernel::Providers;
use crate::model::world_storage::WorldMeta;

/// Stops the start when a world names a generator that the core had before
/// ([ADR-0564](../../../../docs/adr/ADR-0564-the-core-does-not-generate-vanilla-terrain.md)).
pub(super) fn check_named(w: &WorldDef, p: &super::WorldProviders) -> anyhow::Result<()> {
    let removed = ["vanilla:overworld", "vanilla:nether", "vanilla:end"];
    let named = w.generator.as_deref();
    if let Some(id) = named.filter(|id| removed.contains(id) && !p.generators.contains_key(*id)) {
        anyhow::bail!(
            "world `{}` has `generator = \"{id}\"`, which Orewyn no longer has: install the \
             plugin `{FALLOW_GENERATOR}` and name it instead",
            w.id
        );
    }
    Ok(())
}

/// Stops the start when the config names no world and storage holds one that the flat
/// generator of the core did not make
/// ([ADR-0556](../../../../docs/adr/ADR-0556-the-core-has-a-flat-generator.md)).
pub(super) fn check_stored(
    config: &Config,
    w: &WorldDef,
    providers: &Providers,
    meta: &WorldMeta,
) -> anyhow::Result<()> {
    let Some(storage) = providers
        .storage
        .as_ref()
        .filter(|_| config.worlds.fallback)
    else {
        return Ok(());
    };
    let preset = storage
        .preset(&w.id)
        .map_err(|e| anyhow::anyhow!("world `{}`: {e}", w.id))?;
    // A converted world can hold chunks without any level file.
    let new = preset.is_none()
        && meta.seed.is_none()
        && meta.spawn.is_none()
        && storage.chunks(&w.id).is_ok_and(|stored| stored.is_empty());
    let ours = matches!(&preset, Some(Preset::Flat(flat))
        if !flat.features && !flat.lakes && flat.structure_sets.as_ref().is_some_and(Vec::is_empty));
    if new || ours {
        return Ok(());
    }
    anyhow::bail!(
        "world `{}`: `{}` holds a world that `orewyn:flat` did not make: install the plugin \
         `{FALLOW_GENERATOR}` and name it in `[worlds.\"{}\"] generator`",
        w.id,
        w.path,
        w.id
    );
}

/// The spawn point that storage or else the generator found, for a world whose config names
/// none: its block, and where players appear with their yaw and pitch.
pub(super) fn found_spawn(
    w: &WorldDef,
    meta: &WorldMeta,
    providers: &Providers,
    ctx: &WorldCtx,
) -> (Option<(i32, i32, i32)>, super::Spawn) {
    if w.spawn_set {
        return (None, None);
    }
    let found = meta.spawn.or_else(|| {
        providers
            .generator
            .as_ref()?
            .spawn(ctx)
            .map(|p| (p.x, p.y, p.z))
    });
    // Only a spawn point of storage has a yaw and pitch of its own.
    let rotation = meta.spawn.map_or([0.0; 2], |_| meta.spawn_rotation);
    let spawn = found.map(|(x, y, z)| {
        let at = (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5);
        (at, rotation)
    });
    (found, spawn)
}

/// The instance saves clocks, weather and more into the folder of a world with any storage.
/// The built-in storages check the links of what they write; this is for one of a plugin.
pub(super) fn check_links(config: &Config, w: &WorldDef) -> anyhow::Result<()> {
    let plugin_storage = w
        .storage
        .as_deref()
        .is_some_and(|id| !crate::instance::first_party::stores_files(id));
    let folder = Path::new(&w.path);
    if plugin_storage && !w.read_only && folder.is_dir() {
        crate::storage::anvil::check_links(folder, &config.worlds.allowed_links)
            .map_err(|e| anyhow::anyhow!("world `{}` did not open: {e}", w.id))?;
    }
    Ok(())
}

/// Has the storage of a world that it may write keep the seed and the spawn point.
pub(super) fn keep(
    providers: &Providers,
    w: &WorldDef,
    seed: i64,
    spawn: Option<(i32, i32, i32)>,
    preset: &Preset,
) -> anyhow::Result<()> {
    if let Some(s) = providers.storage.as_ref().filter(|_| !w.read_only) {
        s.world_ready(&w.id, seed, spawn, preset)
            .map_err(|e| anyhow::anyhow!("world `{}` could not keep its seed: {e}", w.id))?;
    }
    Ok(())
}
