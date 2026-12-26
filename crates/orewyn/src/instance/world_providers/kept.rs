//! What a stored world keeps when the config names no world.

use std::borrow::Cow;

use orewyn_shared::world::Preset;

use crate::config::{Config, WorldDef};
use crate::instance::world_providers::WorldProviders;
use crate::kernel::Providers;
use crate::model::world_storage::WorldMeta;
use crate::vanilla::worldgen::stem::Stem;

/// `w`, or for the world of a config that names none, `w` with `vanilla:overworld` when its
/// storage holds a world that the flat generator of the core did not make
/// ([ADR i1527](../../../../docs/adr/i1527-the-core-has-a-flat-generator.md)).
pub(super) fn as_stored<'a>(
    config: &Config,
    w: &'a WorldDef,
    providers: &Providers,
    meta: &WorldMeta,
    linked: &WorldProviders,
) -> anyhow::Result<Cow<'a, WorldDef>> {
    let Some(storage) = providers
        .storage
        .as_ref()
        .filter(|_| config.worlds.fallback)
    else {
        return Ok(Cow::Borrowed(w));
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
        return Ok(Cow::Borrowed(w));
    }
    let overworld = Stem::OVERWORLD.id;
    anyhow::ensure!(
        linked.generators.contains_key(overworld),
        "world `{}`: `{}` holds a world that `orewyn:flat` did not make, so it needs \
         `{overworld}`, which `[plugins]` turns off",
        w.id,
        w.path
    );
    Ok(Cow::Owned(WorldDef {
        generator: Some(overworld.to_owned()),
        preset: Preset::Normal,
        ..w.clone()
    }))
}
