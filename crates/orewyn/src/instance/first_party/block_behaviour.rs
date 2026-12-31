//! `vanilla:blocks` with `vanilla:redstone`, the block behaviour of every world.

use std::sync::Arc;

use orewyn_shared::world::{BiomeRegistry, BlockRegistry};

use crate::config::Config;
use crate::plugin::{Part, Parts};
use crate::vanilla::blocks::{LeftOut, VanillaBlocks};
use crate::vanilla::redstone::{RedstoneLive, Shape};

/// `vanilla:blocks`, with `vanilla:redstone` unless `[plugins]` turns it off.
pub(super) fn vanilla(
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
    tags: &orewyn_datapack::Tags,
) -> anyhow::Result<VanillaBlocks> {
    let dir = config.data_dir.join(crate::version::VERSION_NAME);
    let tables = crate::instance::prepared::block_tables(&config.data_dir)?;
    // Held until the vanilla blocks hold them.
    let _states = crate::instance::prepared::states(&config.data_dir)?;
    let vanilla = VanillaBlocks::from_tables(&dir, tags, tables)?.with_biomes(biomes);
    let parts = Parts::of(&config.plugins.toggles)?;
    let vanilla = vanilla.without(LeftOut {
        growth: !parts.on(Part::Growth),
        copper: !parts.on(Part::Copper),
        portals: !parts.on(Part::Portals),
        hives: !parts.on(Part::Hives),
    });
    if !parts.on(Part::Redstone) {
        return Ok(vanilla);
    }
    let live = RedstoneLive::new(blocks, |state| {
        let (conductor, sturdy) = vanilla.redstone_shape(state);
        Shape {
            conductor,
            sturdy,
            pushing: vanilla.pushing(state),
            instrument: vanilla.instrument(state),
        }
    })
    .with_pistons(vanilla.pistons())
    .with_signals(vanilla.signals());
    Ok(vanilla.with_live(Arc::new(live)))
}
