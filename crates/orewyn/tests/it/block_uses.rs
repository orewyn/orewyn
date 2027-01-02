//! Fluid ticks, the use of items on the world and the block events reach a client
//! (milestone 0.2.3): a test provider answers for a sponge that "flows" and for buckets.

use crate::common;
use crate::common::clock::count_ticks;
use crate::common::scene;

use std::sync::Arc;

use super::block_ticks::{SOFT, becomes};
use common::building::{
    assert_blocks, inventory, joined, plain, providers, seen_until_ack, state, world,
};
use common::clients::only;
use common::logs;
use common::plugins;
use common::worlds::{seen_until, stays};
use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn_shared::world::behaviour::{
    BlockBehaviour, BlockUse, BlockView, Held, ItemUse, Placed, Placement, Pos, Side, Stamps,
    Traits, Used,
};
use orewyn_shared::world::ticks::{Cause, Change, Reaction, TickPriority, TickRandom};

/// Ticks between placing a sponge and its flow.
const DELAY: u32 = 20;

/// Where a bucket puts gold.
const POURED: Pos = [2, 63, 3];

/// A sponge holds a fluid that flows gold east and west; a bucket in the air pours a gold
/// block; a stick on a block does nothing.
struct Fluids {
    sponge: u32,
    gold: u32,
}

impl orewyn_shared::world::behaviour::Builds for Fluids {}

impl orewyn_shared::world::behaviour::TakesHits for Fluids {}
impl orewyn_shared::world::behaviour::Weathers for Fluids {}

impl Stamps for Fluids {}

impl BlockBehaviour for Fluids {
    fn claims(&self, block: &str) -> bool {
        matches!(block, "minecraft:sponge" | "minecraft:emerald_block")
    }

    fn place(&self, _: &dyn BlockView, _: &Placement<'_>) -> Placed {
        Placed::NotMine
    }

    fn update_shape(&self, _: &dyn BlockView, _: Pos, state: u32, _: Side, _: u32) -> u32 {
        state
    }

    fn fluid_of(&self, state: u32) -> Option<&'static str> {
        (state == self.sponge).then_some("minecraft:water")
    }

    fn fluid_tick_after_update(
        &self,
        _: &dyn BlockView,
        _: Pos,
        _: u32,
    ) -> Option<(u32, TickPriority)> {
        Some((DELAY, TickPriority::Normal))
    }

    fn fluid_tick(&self, _: &dyn BlockView, pos: Pos, _: u32, _: &mut TickRandom) -> Reaction {
        let flow = |side: Side| Change {
            cause: Cause::Flow,
            from: pos,
            blocks: vec![(side.from(pos), self.gold)],
        };
        Reaction {
            changes: vec![flow(Side::East), flow(Side::West)],
            ..Reaction::default()
        }
    }

    fn use_block(&self, _: &dyn BlockView, used: &BlockUse<'_>, _: &mut TickRandom) -> Used {
        Used::Done {
            reaction: Reaction {
                blocks: vec![(used.pos, self.gold)],
                ..Reaction::default()
            },
            held: Held::Keep,
        }
    }

    fn use_item(&self, _: &dyn BlockView, used: &ItemUse<'_>, _: &mut TickRandom) -> Used {
        if used.item != "minecraft:bucket" || used.clicked.is_some() {
            return Used::NotMine;
        }
        Used::Done {
            reaction: Reaction {
                blocks: vec![(POURED, self.gold)],
                ..Reaction::default()
            },
            held: Held::Becomes("minecraft:water_bucket".to_owned()),
        }
    }

    fn traits(&self, _: u32) -> Traits {
        SOFT
    }
}

async fn start(config: &Config) -> Instance {
    let fluids = Fluids {
        sponge: state("sponge").unwrap(),
        gold: state("gold_block").unwrap(),
    };
    let providers = providers("stone").block_behaviour(Arc::new(fluids));
    Instance::start_full(config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

async fn pour(client: &mut TestClient) {
    common::building::place(client, "sponge", [0, 62, 3], 1).await;
    becomes(client, [0, 63, 3], state("sponge")).await;
}

#[tokio::test]
async fn a_fluid_tick_flows_also_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = plain(&world("creative", 0.5, Some(&dir.path().join("world"))));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    pour(&mut ann).await;
    drop(ann);
    // The fluid tick still waits.
    instance.shutdown().await;

    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    becomes(&mut ann, [1, 63, 3], state("gold_block")).await;
    becomes(&mut ann, [-1, 63, 3], state("gold_block")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_cancels_one_flow_and_the_other_happens() {
    logs::capture();
    // `test:hands` cancels flows to x < 0.
    let dir = only("test:hands");
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    pour(&mut ann).await;
    becomes(&mut ann, [1, 63, 3], state("gold_block")).await;
    let kept = |c: &TestClient| c.block_at(-1, 63, 3) == state("air");
    stays(&mut ann, 500, kept).await;
    instance.shutdown().await;
}

/// Uses an empty bucket in the air, looking down or up.
async fn use_bucket(client: &mut TestClient, pitch: f32) {
    client
        .set_creative_slot(common::building::HOTBAR, common::building::item("bucket"))
        .await
        .unwrap();
    client
        .use_item(InteractionHand::MainHand, (0.0, pitch), 5)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_bucket_changes_the_world_and_in_survival_the_item() {
    let mut config = plain(&(scene::line() + &world("creative", 0.5, None)));
    plugins::patient(&mut config);
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    scene::gamemode(&instance, "Ann", "survival");
    scene::give(&instance, "Ann", "bucket", 1);
    let bucket = common::building::item("bucket");
    seen_until(&mut ann, |_, got| {
        let held = inventory(got).and_then(|s| s.at(36));
        got.contains(&Seen::GameMode(0)) && held.is_some_and(|s| s.item == bucket)
    })
    .await;
    ann.use_item(InteractionHand::MainHand, (0.0, 30.0), 5)
        .await
        .unwrap();
    let water_bucket = common::building::item("water_bucket");
    let got = seen_until(&mut ann, |_, got| {
        let held = inventory(got).and_then(|s| s.at(36));
        held.is_some_and(|s| s.item == water_bucket)
    })
    .await;
    let slot = inventory(&got).and_then(|s| s.at(36));
    assert_eq!(slot.map(|s| s.item), Some(water_bucket), "{got:?}");
    becomes(&mut ann, POURED, state("gold_block")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_cancels_a_bucket_and_nothing_is_poured() {
    logs::capture();
    // `test:hands` cancels an item use that looks straight up.
    let dir = only("test:hands");
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    use_bucket(&mut ann, -90.0).await;
    seen_until_ack(&mut ann, 5).await;
    let [x, y, z] = POURED;
    stays(&mut ann, 800, |c| c.block_at(x, y, z) == state("air")).await;
    use_bucket(&mut ann, 30.0).await;
    becomes(&mut ann, POURED, state("gold_block")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_click_on_a_block_reaches_its_provider_before_placing() {
    let instance = start(&plain(&world("creative", 0.5, None))).await;
    let mut ann = joined(&instance, "Ann").await;
    common::building::place(&mut ann, "emerald_block", [0, 62, 3], 1).await;
    becomes(&mut ann, [0, 63, 3], state("emerald_block")).await;
    // The held block is not placed: the clicked one answers.
    common::building::place(&mut ann, "stone", [0, 63, 3], 2).await;
    becomes(&mut ann, [0, 63, 3], state("gold_block")).await;
    assert_blocks(&ann, &[([0, 64, 3], state("air"))]);
    instance.shutdown().await;
}
