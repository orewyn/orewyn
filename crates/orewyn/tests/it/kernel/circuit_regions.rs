//! A loaded circuit keeps the sections that it spans active.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use orewyn::vanilla::blocks::VanillaBlocks;
use orewyn::vanilla::redstone::{RedstoneLive, Shape};
use orewyn_kernel::replay::Stepper;
use orewyn_kernel::{ChunkWorld, EventSettings, PortalLinks, Providers, Settings};
use orewyn_model::model::{Acted, ClientAction, Fed, Input, Movement, PlayerProfile, WorldSet};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{Chunk, Dimension, Formats, Status, StatusPlan, Strategy};
use uuid::Uuid;

use crate::common::flat::registry;
use crate::kernel::common::{parts_full, request};

/// Where the second player stands: three sections of 128 blocks lie between the two players.
const FAR: i32 = 640;

/// Nothing but a line of redstone dust from the first player to the second, when it has one.
struct Line {
    dust: Option<u32>,
}

impl WorldGenerator for Line {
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
        if let Some(dust) = self.dust {
            let west = chunk.pos.x * 16;
            for x in west..west + 16 {
                if chunk.pos.z == 0 && (0..=FAR).contains(&x) {
                    chunk.set_block(x, 64, 0, dust);
                }
            }
        }
        chunk.status = status;
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<(i32, i32, i32)> {
        None
    }
}

pub(super) fn world(dust: bool) -> ChunkWorld {
    let data = Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1"
    ));
    let blocks = VanillaBlocks::load(data).unwrap();
    let live = RedstoneLive::new(&registry(), |state| {
        let (conductor, sturdy) = blocks.redstone_shape(state);
        Shape {
            conductor,
            sturdy,
            pushing: blocks.pushing(state),
            instrument: blocks.instrument(state),
        }
    });
    let registry = registry();
    let dust = dust.then(|| registry.state_id("minecraft:redstone_wire", &[]).unwrap());
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: registry.global_bits(),
        },
        biomes: Strategy::Biomes { global_bits: 7 },
    };
    ChunkWorld {
        preset: orewyn_shared::world::Preset::Normal,
        providers: Providers {
            generator: Some(Arc::new(Line { dust })),
            blocks: vec![Arc::new(blocks.with_live(Arc::new(live)))],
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
            // Each player loads the line up to the middle.
            view_distance: 20,
            unload_delay: 1000,
            save_interval: 0,
            read_only: false,
            lights_portals: true,
            beside_ticks: false,
        },
        portals: PortalLinks::default(),
    }
}

/// Two players, [`FAR`] apart; returns whether the column between them, which neither footprint
/// covers, is active once the chunks loaded.
fn middle_is_active(dust: bool) -> bool {
    let worlds = WorldSet::default();
    let id = worlds.default.clone();
    let name = id.clone();
    let (mut parts, link) = parts_full(Vec::new(), worlds, 3, EventSettings::default());
    parts.chunk_worlds = BTreeMap::from([(id, world(dust))]);
    let mut stepper = Stepper::new(parts, false);
    let uuids = [Uuid::from_u128(1), Uuid::from_u128(2)];
    let _held: Vec<Fed> = uuids
        .iter()
        .map(|&uuid| {
            link.feed(Input::Joined {
                profile: PlayerProfile {
                    uuid,
                    name: format!("p{}", uuid.as_u128()),
                },
                connection: request().connection,
                saved: None,
            })
        })
        .collect();
    stepper.step().unwrap();
    let movement = Movement {
        position: Some([f64::from(FAR), 65.0, 0.5]),
        rotation: None,
        on_ground: false,
        horizontal_collision: false,
    };
    link.acted(Acted::new(uuids[1], ClientAction::Move(movement)).unwrap());
    for _ in 0..10 {
        stepper.step().unwrap();
    }
    stepper.is_active(&name, FAR / 2, 0)
}

#[test]
fn a_loaded_circuit_keeps_the_sections_that_it_spans_active() {
    assert!(
        !middle_is_active(false),
        "without a circuit nothing runs between the players"
    );
    assert!(middle_is_active(true), "the dust makes the sections active");
}
