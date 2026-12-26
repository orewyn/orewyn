//! Which overworld preset a configured world has.

use orewyn_shared::world::Preset;
use orewyn_shared::world::provider::WorldCtx;

use crate::kernel::Providers;

/// The overworld preset of a world: the one that its storage keeps, else the config's. A
/// stored `normal` leaves the config's, since orewyn writes it for every new world. So does a
/// stored preset that names what only a data pack has.
pub(crate) fn preset_of(
    providers: &Providers,
    w: &crate::config::WorldDef,
) -> anyhow::Result<Preset> {
    let stored = match &providers.storage {
        Some(storage) => storage
            .preset(&w.id)
            .map_err(|e| anyhow::anyhow!("world `{}`: {e}", w.id))?,
        None => None,
    };
    let Some(stored) = stored.filter(|p| *p != Preset::Normal) else {
        return Ok(w.preset.clone());
    };
    // A slow generator is a plugin, which has not loaded yet: the host asks it once it has.
    if let Some(generator) = providers.generator.as_ref().filter(|g| !g.slow()) {
        let ctx = WorldCtx {
            world: w.id.clone(),
            seed: 0,
            structures: w.structures,
            dimension: w.dimension.clone(),
            preset: stored.clone(),
        };
        if let Err(e) = generator.dimension_types(&ctx) {
            tracing::warn!(
                minecraft.world.id = %w.id,
                exception.message = %e,
                "the preset of the stored world is left out"
            );
            return Ok(w.preset.clone());
        }
    }
    if w.preset != Preset::Normal && w.preset != stored {
        tracing::warn!(
            minecraft.world.id = %w.id,
            "the stored world has another preset, which wins over `preset`"
        );
    }
    Ok(stored)
}
