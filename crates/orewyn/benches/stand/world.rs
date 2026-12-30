//! The world of the benchmark: stone up to [`GROUND`], with the vanilla blocks.

use std::path::Path;
use std::sync::{Arc, LazyLock};

use orewyn::vanilla::blocks::VanillaBlocks;
use orewyn::vanilla::redstone::{RedstoneLive, Shape};
use orewyn_kernel::{ChunkWorld, PortalLinks, Providers, Settings};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    BlockRegistry, Chunk, Dimension, Formats, Preset, Status, StatusPlan, Strategy,
};

/// The highest block of the ground.
pub(crate) const GROUND: i32 = 63;

const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla/26.4.1");

static REGISTRY: LazyLock<BlockRegistry> = LazyLock::new(|| {
    let path = Path::new(DATA).join("reports/blocks.json");
    let text = std::fs::read_to_string(path).unwrap();
    BlockRegistry::from_report(&text).unwrap()
});

/// The state ID of a block with these properties, the rest at their defaults.
pub(crate) fn state(name: &str, properties: &[(&str, &str)]) -> u32 {
    REGISTRY.state_id(name, properties).unwrap()
}

struct Ground(u32);

impl WorldGenerator for Ground {
    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        StatusPlan::single(Status::Features)
    }

    fn generate(
        &self,
        _: &WorldCtx,
        mut chunk: Chunk,
        status: Status,
        _: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let (west, north) = (chunk.pos.x * 16, chunk.pos.z * 16);
        for (x, z) in (0..256).map(|i| (west + i % 16, north + i / 16)) {
            for y in GROUND - 7..=GROUND {
                chunk.set_block(x, y, z, self.0);
            }
        }
        chunk.status = status;
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<orewyn_shared::world::BlockPos> {
        Some([0, GROUND + 1, 0].into())
    }
}

/// The vanilla blocks. With `redstone`, circuits run.
fn blocks(redstone: bool) -> VanillaBlocks {
    let blocks = VanillaBlocks::load(Path::new(DATA)).unwrap();
    if !redstone {
        return blocks;
    }
    let live = RedstoneLive::new(&REGISTRY, |state| {
        let (conductor, sturdy) = blocks.redstone_shape(state);
        Shape {
            conductor,
            sturdy,
            pushing: blocks.pushing(state),
            instrument: blocks.instrument(state),
        }
    });
    blocks.with_live(Arc::new(live))
}

pub(crate) fn world(redstone: bool) -> ChunkWorld {
    let registry = REGISTRY.clone();
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: registry.global_bits(),
        },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    ChunkWorld {
        preset: Preset::Normal,
        providers: Providers {
            generator: Some(Arc::new(Ground(state("minecraft:stone", &[])))),
            blocks: vec![Arc::new(blocks(redstone))],
            ..Providers::default()
        },
        seed: 0,
        structures: false,
        settings: Settings {
            dimension_type: "minecraft:overworld".to_owned(),
            dimension: Dimension {
                min_y: -64,
                height: 384,
                sky_light: true,
            },
            formats,
            air: 0,
            blocks: Some(Arc::new(registry)),
            biome: 0,
            view_distance: 8,
            unload_delay: 1000,
            save_interval: 0,
            read_only: false,
            lights_portals: true,
            beside_ticks: false,
            max_chained_neighbor_updates: 1_000_000,
        },
        portals: PortalLinks::default(),
    }
}
