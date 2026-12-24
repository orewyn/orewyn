//! `vanilla:blocks` with `vanilla:redstone`, the block behaviour of every world.

use std::sync::Arc;

use orewyn_shared::world::{BiomeRegistry, BlockRegistry};

use crate::config::Config;
use crate::plugin::Toggles;
use crate::vanilla::blocks::VanillaBlocks;
use crate::vanilla::redstone::{RedstoneLive, Shape};

const REDSTONE: &str = "vanilla:redstone";

/// `vanilla:blocks`, with `vanilla:redstone` unless `[plugins]` turns it off.
pub(super) fn vanilla(
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
) -> anyhow::Result<VanillaBlocks> {
    let dir = config.data_dir.join(crate::version::VERSION_NAME);
    let vanilla = VanillaBlocks::load(&dir)?.with_biomes(biomes);
    let toggles = Toggles::new(config.plugins.toggles.iter().map(|(k, v)| (k.as_str(), *v)))?;
    if !toggles.enabled(&REDSTONE.parse()?) {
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
