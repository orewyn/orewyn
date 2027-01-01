//! Within the bounds of a structure with spawn overrides, the cycle spawns the mobs of the
//! structure and not those of the biome (ADR-0409).

use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use crate::common::scene;
use std::sync::Arc;
use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::storage::anvil::structures_opaque;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::structures::{ChunkStructures, CodedPiece, SavedPiece, StructureStart};
use orewyn_shared::world::{BlockPos, Chunk, Status, StatusPlan};

use crate::common;
use common::building::{hostile, joined, mob_world, registry_id};
use common::flat::{Flat, flat};
use common::plugins;
use common::worlds::others_until;

const MIDNIGHT: u64 = 18_000;

/// The flat world, with one structure over every chunk around the player.
pub(crate) struct Built {
    pub(crate) flat: Arc<Flat>,
    pub(crate) id: &'static str,
    /// The x of the chunk that holds the start.
    pub(crate) start: i32,
}

impl WorldGenerator for Built {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.flat.plan(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        around: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let mut chunk = self.flat.generate(ctx, chunk, status, around)?;
        let starts = if (chunk.pos.x, chunk.pos.z) == (self.start, 0) {
            vec![StructureStart {
                id: self.id.to_owned(),
                chunk: [self.start, 0].into(),
                pieces: vec![SavedPiece::Coded(CodedPiece {
                    id: "minecraft:test",
                    bounding_box: [-200, 0, -200, 200, 100, 200],
                    orientation: -1,
                    depth: 0,
                    data: std::collections::BTreeMap::default(),
                })],
            }]
        } else {
            Vec::new()
        };
        chunk.opaque = structures_opaque(&ChunkStructures {
            starts,
            references: vec![(self.id.to_owned(), vec![[self.start, 0].into()])],
        })
        .into();
        Ok(chunk)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<BlockPos> {
        self.flat.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.flat.dimension_types(ctx)
    }
}

/// The types of the mobs that appear in a flat world under `structure` at `time`, with its
/// start in the chunk at x `start`: those of five seconds, which with `some` begin at the first
/// mob. A far start loads before anything spawns, so no fixed time is long enough for one.
async fn spawned(structure: &'static str, start: i32, time: u64, some: bool) -> Vec<i32> {
    let text = mob_world("creative");
    let built = Arc::new(Built {
        flat: flat(),
        id: structure,
        start,
    });
    let providers = WorldProviders::default().generator("test:flat", built);
    let instance = Instance::start_full(
        &plugins::config(&scene::add(hostile()), &text),
        Vec::new(),
        None,
        &providers,
    )
    .await
    .inspect(count_ticks)
    .unwrap();
    scene::gamerule(&instance, "advance_time", false);
    scene::time(&instance, time);
    let mut ann: TestClient = joined(&instance, "Ann").await;
    let mut others = Vec::new();
    if some {
        let came = |o: &Other| matches!(o, Other::Spawned { .. });
        others = others_until(&mut ann, |seen| seen.iter().any(came)).await;
    }
    others.extend(ann.others_in(Duration::from_secs(5)).await.unwrap());
    instance.shutdown().await;
    others
        .into_iter()
        .filter_map(|seen| match seen {
            Other::Spawned { kind, .. } => Some(kind),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn an_outpost_spawns_its_pillagers_in_place_of_the_monsters_of_the_biome() {
    let kinds = spawned("minecraft:pillager_outpost", 0, MIDNIGHT, true).await;
    let pillager = registry_id("entity_type", "pillager");
    assert!(!kinds.is_empty(), "nothing spawned");
    assert!(kinds.iter().all(|&k| k == pillager), "{kinds:?}");
}

#[tokio::test]
async fn an_ancient_city_spawns_nothing() {
    let kinds = spawned("minecraft:ancient_city", 0, MIDNIGHT, false).await;
    assert!(kinds.is_empty(), "{kinds:?}");
}

#[tokio::test]
async fn a_structure_whose_start_is_beyond_the_view_spawns_its_mobs() {
    let kinds = spawned("minecraft:pillager_outpost", 40, MIDNIGHT, true).await;
    let pillager = registry_id("entity_type", "pillager");
    assert!(!kinds.is_empty(), "nothing spawned");
    assert!(kinds.iter().all(|&k| k == pillager), "{kinds:?}");
}
