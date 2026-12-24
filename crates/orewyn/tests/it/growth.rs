//! Growth in a running world: wheat matures and a sapling becomes a tree in front of a client,
//! and bone meal that the client uses grows wheat (milestone 0.2.3).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::sync::Arc;

use common::building::{joined, place, state, state_of, world};
use common::flat::{Flat, registry};
use common::logs;
use common::worlds::seen;
use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::TestClient;
use orewyn_shared::world::Chunk;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{Status, StatusPlan};

const WHEAT: [i32; 3] = [3, 63, 0];
const SAPLING: [i32; 3] = [-6, 63, 5];

/// Flat stone with a wheat on wet farmland and an oak sapling on grass.
struct Garden {
    stone: Arc<Flat>,
    blocks: [([i32; 3], u32); 4],
}

impl Garden {
    fn new() -> Self {
        let below = |[x, y, z]: [i32; 3]| [x, y - 1, z];
        let of = |text| state_of(text).unwrap();
        let registry = registry();
        let id = |name| registry.state_id(name, &[]).unwrap();
        Self {
            stone: Arc::new(Flat {
                bedrock: id("minecraft:bedrock"),
                stone: id("minecraft:stone"),
                glowstone: 0,
            }),
            blocks: [
                (below(WHEAT), of("farmland[moisture=7]")),
                (WHEAT, of("wheat")),
                (below(SAPLING), of("grass_block")),
                (SAPLING, of("oak_sapling")),
            ],
        }
    }
}

impl WorldGenerator for Garden {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.stone.plan(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        neighbours: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let mut chunk = self.stone.generate(ctx, chunk, status, neighbours)?;
        for ([x, y, z], state) in self.blocks {
            if (x >> 4, z >> 4) == (chunk.pos.x, chunk.pos.z) {
                chunk.set_block(x, y, z, state);
            }
        }
        Ok(chunk)
    }

    fn spawn(&self, ctx: &WorldCtx) -> Option<(i32, i32, i32)> {
        self.stone.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.stone.dimension_types(ctx)
    }
}

async fn start(random_tick_speed: u32) -> Instance {
    logs::capture();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{}\
         [tick]\nrandom-tick-speed = {random_tick_speed}\n",
        world("creative", 0.5, None)
    );
    let config = Config::from_toml(&text).expect("test config");
    let providers = WorldProviders::default().generator("test:flat", Arc::new(Garden::new()));
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .expect("instance starts")
}

/// Waits until the client sees one of `want` at `at`, for at most 60 seconds.
async fn sees(client: &mut TestClient, at: [i32; 3], want: &[Option<u32>]) {
    let [x, y, z] = at;
    for _ in 0..600 {
        if want.contains(&client.block_at(x, y, z)) {
            return;
        }
        seen(client, 100).await;
    }
    panic!(
        "at {x} {y} {z}: {:?}, not one of {want:?}",
        client.block_at(x, y, z)
    );
}

#[tokio::test]
async fn wheat_matures_and_a_sapling_grows_a_tree() {
    let instance = start(4096).await;
    let mut ann = joined(&instance, "Ann").await;
    sees(&mut ann, WHEAT, &[state_of("wheat[age=7]")]).await;
    sees(&mut ann, SAPLING, &[state("oak_log")]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_random_tick_speed_rule_wins_over_the_config() {
    let instance = start(0).await;
    let mut ann = joined(&instance, "Ann").await;
    sees(&mut ann, WHEAT, &[state_of("wheat[age=0]")]).await;
    instance.command("gamerule random_tick_speed 4096");
    sees(&mut ann, WHEAT, &[state_of("wheat[age=7]")]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn bone_meal_of_a_client_grows_wheat() {
    let instance = start(0).await;
    let mut ann = joined(&instance, "Ann").await;
    sees(&mut ann, WHEAT, &[state_of("wheat[age=0]")]).await;
    place(&mut ann, "bone_meal", WHEAT, 1).await;
    let grown: Vec<Option<u32>> = (2..=5)
        .map(|age| state_of(&format!("wheat[age={age}]")))
        .collect();
    sees(&mut ann, WHEAT, &grown).await;
    instance.shutdown().await;
}
