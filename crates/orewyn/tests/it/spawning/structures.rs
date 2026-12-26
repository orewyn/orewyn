//! Within the bounds of a structure with spawn overrides, the cycle spawns the mobs of the
//! structure and not those of the biome (ADR i0683).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::sync::Arc;
use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::storage::anvil::structures_opaque;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::structures::{ChunkStructures, CodedPiece, SavedPiece, StructureStart};
use orewyn_shared::world::{Chunk, Status, StatusPlan};

use crate::common;
use common::building::{joined, plain, registry_id, world};
use common::flat::{Flat, flat};

/// The flat world, with one structure over every chunk around the player.
pub(crate) struct Built {
    pub(crate) flat: Arc<Flat>,
    pub(crate) id: &'static str,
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
        let starts = if (chunk.pos.x, chunk.pos.z) == (0, 0) {
            vec![StructureStart {
                id: self.id.to_owned(),
                chunk: (0, 0),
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
            references: vec![(self.id.to_owned(), vec![(0, 0)])],
        });
        Ok(chunk)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<(i32, i32, i32)> {
        self.flat.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.flat.dimension_types(ctx)
    }
}

/// The types of the mobs that appear in a flat world under `structure` at `time`.
async fn spawned(structure: &'static str, time: &str) -> Vec<i32> {
    let text = world("creative", 0.5, None).replace(
        "generator",
        "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator",
    );
    let built = Arc::new(Built {
        flat: flat(),
        id: structure,
    });
    let providers = WorldProviders::default().generator("test:flat", built);
    let instance = Instance::start_full(&plain(&text), Vec::new(), None, &providers)
        .await
        .unwrap();
    instance.command("gamerule advance_time false");
    instance.command(&format!("time set {time}"));
    let mut ann: TestClient = joined(&instance, "Ann").await;
    let others = ann.others_for(Duration::from_secs(5)).await.unwrap();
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
    let kinds = spawned("minecraft:pillager_outpost", "midnight").await;
    let pillager = registry_id("entity_type", "pillager");
    assert!(!kinds.is_empty(), "nothing spawned");
    assert!(kinds.iter().all(|&k| k == pillager), "{kinds:?}");
}

#[tokio::test]
async fn an_ancient_city_spawns_nothing() {
    let kinds = spawned("minecraft:ancient_city", "midnight").await;
    assert!(kinds.is_empty(), "{kinds:?}");
}
