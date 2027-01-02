//! Water from a saved tick and from a bucket, with the vanilla blocks (milestone 0.2.3). The
//! flow itself is compared with vanilla by the block cases.

use crate::common::clock::count_ticks;
use std::sync::Arc;

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::ticks::{SavedTick, TickPriority};
use orewyn_shared::world::{BlockPos, Chunk, Status, StatusPlan};

use crate::common::building::{
    HOTBAR, assert_blocks, item, joined, plain, seen_until_ack, sees, state, state_of, world,
};
use crate::common::clients::only;
use crate::common::flat::Flat;
use crate::common::logs;
use crate::common::mobs::spawned;
use crate::common::plugins;
use crate::common::scene;
use crate::common::worlds::{others_until, stays};

/// The flat world with one block more, and its fluid tick waiting as in a saved chunk.
struct With {
    flat: Arc<Flat>,
    at: Pos,
    block: u32,
    fluid: Option<&'static str>,
}

impl WorldGenerator for With {
    fn plan(&self, ctx: &WorldCtx) -> StatusPlan {
        self.flat.plan(ctx)
    }

    fn generate(
        &self,
        ctx: &WorldCtx,
        chunk: Chunk,
        status: Status,
        near: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let mut chunk = self.flat.generate(ctx, chunk, status, near)?;
        let [x, y, z] = self.at;
        if (x.div_euclid(16), z.div_euclid(16)) == (chunk.pos.x, chunk.pos.z) {
            chunk.set_block(x, y, z, self.block);
            chunk
                .ticks
                .make_mut()
                .fluids
                .extend(self.fluid.map(|name| SavedTick {
                    pos: BlockPos { x, y, z },
                    name: name.to_owned(),
                    delay: 5,
                    priority: TickPriority::Normal,
                }));
        }
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<BlockPos> {
        None
    }

    fn dimension_types(&self, ctx: &WorldCtx) -> Result<Vec<String>, String> {
        self.flat.dimension_types(ctx)
    }
}

async fn start(config: &Config, with: With) -> Instance {
    let providers = WorldProviders::default().generator("test:flat", Arc::new(with));
    Instance::start_full(config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

fn with(at: Pos, block: &str, fluid: Option<&'static str>) -> With {
    let flat = Arc::new(Flat {
        bedrock: state("bedrock").unwrap(),
        stone: state("stone").unwrap(),
        glowstone: 0,
    });
    With {
        flat,
        at,
        block: state_of(block).unwrap(),
        fluid,
    }
}

/// Waits until the client sees `want` at `at`.
async fn becomes(client: &mut TestClient, at: Pos, want: Option<u32>) {
    sees(client, &[(at, want)]).await;
}

#[tokio::test]
async fn a_saved_fluid_tick_runs() {
    let config = plain(&world("creative", 0.5, None));
    let water = with([0, 63, 3], "water", Some("minecraft:water"));
    let instance = start(&config, water).await;
    let mut ann = joined(&instance, "Ann").await;
    becomes(&mut ann, [1, 63, 3], state_of("water[level=1]")).await;
    becomes(&mut ann, [7, 63, 3], state_of("water[level=7]")).await;
    assert_blocks(&ann, &[([8, 63, 3], state("air"))]);
    instance.shutdown().await;
}

/// Vanilla has no flowing fluid types: it saves the tick of flowing water as one of water.
#[tokio::test]
async fn a_saved_tick_of_water_runs_on_flowing_water() {
    let config = plain(&world("creative", 0.5, None));
    let flowing = with([0, 63, 3], "water[level=1]", Some("minecraft:water"));
    let instance = start(&config, flowing).await;
    let mut ann = joined(&instance, "Ann").await;
    // No source feeds it, so its tick dries it up.
    becomes(&mut ann, [0, 63, 3], state("air")).await;
    instance.shutdown().await;
}

async fn pour(client: &mut TestClient, pitch: f32, sequence: i32) {
    client
        .set_creative_slot(HOTBAR, item("water_bucket"))
        .await
        .unwrap();
    client.look(0.0, pitch).await.unwrap();
    client
        .use_item(InteractionHand::MainHand, (0.0, pitch), sequence)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_plugin_cancels_a_water_bucket_and_no_water_appears() {
    logs::capture();
    // `test:hands` cancels an item use that looks straight up.
    let dir = only("test:hands");
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    // Water poured against the block above appears below it.
    let ceiling = with([0, 66, 0], "stone", None);
    let instance = start(&config, ceiling).await;
    let mut ann = joined(&instance, "Ann").await;
    pour(&mut ann, -90.0, 1).await;
    seen_until_ack(&mut ann, 1).await;
    stays(&mut ann, 800, |c| c.block_at(0, 65, 0) == state("air")).await;
    pour(&mut ann, -75.0, 2).await;
    becomes(&mut ann, [0, 65, 0], state("water")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_lets_a_cod_out_of_a_bucket() {
    let config = plain(&world("creative", 0.5, None));
    let ceiling = with([0, 66, 0], "stone", None);
    let instance = start(&config, ceiling).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.set_creative_slot(HOTBAR, item("cod_bucket"))
        .await
        .unwrap();
    ann.look(0.0, -75.0).await.unwrap();
    ann.use_item(InteractionHand::MainHand, (0.0, -75.0), 1)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| spawned(got, "cod") > 0).await;
    assert_eq!(spawned(&got, "cod"), 1, "{got:?}");
    sees(&mut ann, &[([0, 65, 0], state("water"))]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_water_bucket_pours_into_the_torch_that_its_ray_passes_over() {
    let mut config = plain(&(scene::line() + &world("creative", 0.5, None)));
    plugins::patient(&mut config);
    let instance = start(&config, with([3, 63, 0], "stone", None)).await;
    let mut ann = joined(&instance, "Ann").await;
    scene::block(&instance, [2, 63, 0], "torch");
    becomes(&mut ann, [2, 63, 0], state("torch")).await;
    ann.set_creative_slot(HOTBAR, item("water_bucket"))
        .await
        .unwrap();
    // Over the torch, at the face of the stone behind it.
    ann.look(-90.0, 16.0).await.unwrap();
    ann.use_item(InteractionHand::MainHand, (-90.0, 16.0), 1)
        .await
        .unwrap();
    // A source in the torch's own block, and none above it to flow down.
    becomes(&mut ann, [2, 63, 0], state("water")).await;
    assert_blocks(&ann, &[([2, 64, 0], state("air"))]);
    instance.shutdown().await;
}
