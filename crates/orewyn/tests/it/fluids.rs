//! Water from a saved tick and from a bucket, with the vanilla blocks (milestone 0.2.3). The
//! flow itself is compared with vanilla by the block cases.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::sync::Arc;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::ticks::{SavedTick, TickPriority};
use orewyn_shared::world::{BlockPos, Chunk, Status, StatusPlan};

use crate::common::building::{HOTBAR, assert_blocks, item, joined, state, state_of, world};
use crate::common::clients::only;
use crate::common::flat::Flat;
use crate::common::logs;
use crate::common::plugins;
use crate::common::worlds::{entity_kind, seen};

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
            chunk.ticks.fluids.extend(self.fluid.map(|name| SavedTick {
                pos: BlockPos { x, y, z },
                name: name.to_owned(),
                delay: 5,
                priority: TickPriority::Normal,
            }));
        }
        Ok(chunk)
    }

    fn spawn(&self, _: &WorldCtx) -> Option<(i32, i32, i32)> {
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
        block: state(block).unwrap(),
        fluid,
    }
}

/// Waits until the client sees `want` at `at`.
async fn becomes(client: &mut TestClient, at: Pos, want: Option<u32>) {
    let [x, y, z] = at;
    for _ in 0..100 {
        if client.block_at(x, y, z) == want {
            break;
        }
        seen(client, 100).await;
    }
    assert_blocks(client, &[(at, want)]);
}

#[tokio::test]
async fn a_saved_fluid_tick_runs() {
    logs::capture();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{}",
        world("creative", 0.5, None)
    );
    let config = Config::from_toml(&text).expect("test config");
    let water = with([0, 63, 3], "water", Some("minecraft:water"));
    let instance = start(&config, water).await;
    let mut ann = joined(&instance, "Ann").await;
    becomes(&mut ann, [1, 63, 3], state_of("water[level=1]")).await;
    becomes(&mut ann, [7, 63, 3], state_of("water[level=7]")).await;
    assert_blocks(&ann, &[([8, 63, 3], state("air"))]);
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
    seen(&mut ann, 800).await;
    assert_blocks(&ann, &[([0, 65, 0], state("air"))]);
    pour(&mut ann, -75.0, 2).await;
    becomes(&mut ann, [0, 65, 0], state("water")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_lets_a_cod_out_of_a_bucket() {
    logs::capture();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{}",
        world("creative", 0.5, None)
    );
    let config = Config::from_toml(&text).expect("test config");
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
    let got = ann.others_for(Duration::from_millis(1_500)).await.unwrap();
    let cod = entity_kind("cod");
    let spawned = got
        .iter()
        .filter(|o| matches!(o, Other::Spawned { kind, .. } if *kind == cod));
    assert_eq!(spawned.count(), 1, "{got:?}");
    assert_blocks(&ann, &[([0, 65, 0], state("water"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_water_bucket_pours_into_the_torch_that_its_ray_passes_over() {
    logs::capture();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{}",
        world("creative", 0.5, None)
    );
    let config = Config::from_toml(&text).expect("test config");
    let instance = start(&config, with([3, 63, 0], "stone", None)).await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 2 63 0 torch");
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
