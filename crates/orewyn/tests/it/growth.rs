//! Growth in a running world: wheat matures and a sapling, which no plugin claims, stays,
//! and bone meal of a client leaves a crop that no plugin claims (milestone 0.2.3).

use crate::common;
use crate::common::clock::count_ticks;

use std::sync::Arc;

use common::building::{joined, place, plain, seen_until_ack, state_of, world};
use common::flat::{Flat, registry};
use common::worlds::{seen, stays};
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::TestClient;
use orewyn_shared::world::Chunk;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{BlockPos, Status, StatusPlan};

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

    fn spawn(&self, ctx: &WorldCtx) -> Option<BlockPos> {
        self.stone.spawn(ctx)
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.stone.dimension_types(ctx)
    }
}

async fn start(random_tick_speed: u32) -> Instance {
    let worlds = world("creative", 0.5, None);
    let config = plain(&format!(
        "{worlds}[tick]\nrandom-tick-speed = {random_tick_speed}\n"
    ));
    let providers = WorldProviders::default().generator("test:flat", Arc::new(Garden::new()));
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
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
async fn wheat_matures_and_a_sapling_stays_a_sapling() {
    let instance = start(4096).await;
    let mut ann = joined(&instance, "Ann").await;
    sees(&mut ann, WHEAT, &[state_of("wheat[age=7]")]).await;
    let [x, y, z] = SAPLING;
    let sapling = move |c: &TestClient| c.block_at(x, y, z) == state_of("oak_sapling");
    stays(&mut ann, 1_000, sapling).await;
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
async fn bone_meal_on_a_crop_that_nobody_claims_does_nothing() {
    let instance = start(0).await;
    let mut ann = joined(&instance, "Ann").await;
    sees(&mut ann, WHEAT, &[state_of("wheat[age=0]")]).await;
    place(&mut ann, "bone_meal", WHEAT, 1).await;
    seen_until_ack(&mut ann, 1).await;
    let [x, y, z] = WHEAT;
    let young = move |c: &TestClient| c.block_at(x, y, z) == state_of("wheat[age=0]");
    stays(&mut ann, 1_000, young).await;
    instance.shutdown().await;
}
