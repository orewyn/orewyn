//! Scheduled ticks and random ticks reach a client: a block that a test provider answers for
//! changes when its tick comes, also after a restart (milestone 0.2.3).

use crate::common;
use crate::common::clock::count_ticks;
use crate::common::scene;

use std::sync::Arc;

use common::building::{assert_blocks, joined, passes, place, providers, sees, state, world};
use common::logs;
use common::plugins;
use common::worlds::{seen, stays};
use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn_shared::world::behaviour::{
    BlockBehaviour, BlockView, Placed, Placement, Pos, Side, Stamps, Traits,
};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

/// A full block that a hand breaks soon.
pub(crate) const SOFT: Traits = Traits {
    hardness: 0.6,
    needs_tool: false,
    full_cube: true,
    blocks_motion: true,
    fluid: false,
    leaves: false,
    replaceable: false,
    conductor: true,
};

/// Ticks between placing a sponge and its change.
const DELAY: u32 = 60;

/// Sponge turns to gold by a scheduled tick; netherrack to glowstone by a random tick.
struct Ticking {
    sponge: u32,
    gold: u32,
    netherrack: u32,
    glowstone: u32,
}

fn ticking() -> Arc<Ticking> {
    Arc::new(Ticking {
        sponge: state("sponge").unwrap(),
        gold: state("gold_block").unwrap(),
        netherrack: state("netherrack").unwrap(),
        glowstone: state("glowstone").unwrap(),
    })
}

impl orewyn_shared::world::behaviour::Builds for Ticking {}

impl orewyn_shared::world::behaviour::TakesHits for Ticking {}
impl orewyn_shared::world::behaviour::Weathers for Ticking {}

impl Stamps for Ticking {}

impl BlockBehaviour for Ticking {
    fn claims(&self, block: &str) -> bool {
        matches!(block, "minecraft:sponge" | "minecraft:netherrack")
    }

    fn place(&self, _: &dyn BlockView, _: &Placement<'_>) -> Placed {
        Placed::NotMine
    }

    fn update_shape(&self, _: &dyn BlockView, _: Pos, state: u32, _: Side, _: u32) -> u32 {
        state
    }

    fn tick_after_update(
        &self,
        _: &dyn BlockView,
        _: Pos,
        state: u32,
    ) -> Option<(u32, TickPriority)> {
        (state == self.sponge).then_some((DELAY, TickPriority::Normal))
    }

    fn scheduled_tick(&self, _: &dyn BlockView, pos: Pos, _: u32, _: &mut TickRandom) -> Reaction {
        Reaction {
            blocks: vec![(pos, self.gold)],
            ..Reaction::default()
        }
    }

    fn ticks_randomly(&self, state: u32) -> bool {
        state == self.netherrack
    }

    fn random_tick(&self, _: &dyn BlockView, pos: Pos, _: u32, _: &mut TickRandom) -> Reaction {
        Reaction {
            blocks: vec![(pos, self.glowstone)],
            ..Reaction::default()
        }
    }

    fn traits(&self, _: u32) -> Traits {
        SOFT
    }
}

async fn start(extra: &str) -> Instance {
    logs::capture();
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let scene = scene::line();
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{scene}{extra}"
    );
    let mut config = Config::from_toml(&text).expect("test config");
    plugins::patient(&mut config);
    let providers = providers("stone").block_behaviour(ticking());
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

/// Waits until the client sees `want` at `at`, and checks that it does.
pub(crate) async fn becomes(client: &mut TestClient, at: [i32; 3], want: Option<u32>) {
    sees(client, &[(at, want)]).await;
}

#[tokio::test]
async fn a_scheduled_tick_changes_the_block_also_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;

    place(&mut ann, "sponge", [3, 62, 0], 1).await;
    becomes(&mut ann, [3, 63, 0], state("sponge")).await;
    becomes(&mut ann, [3, 63, 0], state("gold_block")).await;

    // This one is still waiting when the instance stops.
    place(&mut ann, "sponge", [-3, 62, 0], 2).await;
    becomes(&mut ann, [-3, 63, 0], state("sponge")).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    becomes(&mut ann, [-3, 63, 0], state("gold_block")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn random_ticks_reach_blocks_at_the_configured_speed() {
    let still = world("creative", 0.5, None) + "[tick]\nrandom-tick-speed = 0\n";
    let instance = start(&still).await;
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "netherrack", [3, 62, 0], 1).await;
    becomes(&mut ann, [3, 63, 0], state("netherrack")).await;
    let still = |c: &TestClient| c.block_at(3, 63, 0) == state("netherrack");
    stays(&mut ann, 500, still).await;
    drop(ann);
    instance.shutdown().await;

    // 4096 picks in a chunk section reach a given block in most ticks.
    let fast = world("creative", 0.5, None) + "[tick]\nrandom-tick-speed = 4096\n";
    let instance = start(&fast).await;
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "netherrack", [3, 62, 0], 1).await;
    becomes(&mut ann, [3, 63, 0], state("glowstone")).await;
    instance.shutdown().await;
}

/// A block that no test looks at.
const MARK: [i32; 3] = [8, 66, 8];

/// Lets `n` ticks of frozen blocks run and reads what the client is sent of them.
async fn steps(instance: &Instance, client: &mut TestClient, n: u32) {
    let stats = instance.kernel_stats();
    for _ in 0..n {
        stats.pace().step_block_ticks();
    }
    while stats.pace().has_block_steps() {
        seen(client, 50).await;
    }
    // What the steps changed was sent before a block that is set after them.
    let [x, y, z] = MARK;
    let glass = client.block_at(x, y, z) == state("glass");
    let mark = if glass { "stone" } else { "glass" };
    scene::block(instance, MARK, mark);
    passes(client, MARK, mark).await;
}

/// The chunk of the sponge loads in a tick that stands, which the chunks count all the same.
#[tokio::test]
async fn a_tick_of_a_chunk_that_loads_while_frozen_keeps_its_delay() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config).await;
    instance.kernel_stats().pace().freeze_block_ticks();
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "sponge", [3, 62, 0], 1).await;
    becomes(&mut ann, [3, 63, 0], state("sponge")).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config).await;
    instance.kernel_stats().pace().freeze_block_ticks();
    let mut ann = joined(&instance, "Ann").await;
    steps(&instance, &mut ann, DELAY - 1).await;
    assert_blocks(&ann, &[([3, 63, 0], state("sponge"))]);
    steps(&instance, &mut ann, 1).await;
    becomes(&mut ann, [3, 63, 0], state("gold_block")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn frozen_block_ticks_run_one_at_a_time() {
    let instance = start(&world("creative", 0.5, None)).await;
    let stats = instance.kernel_stats();
    stats.pace().freeze_block_ticks();
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "sponge", [3, 62, 0], 1).await;
    becomes(&mut ann, [3, 63, 0], state("sponge")).await;
    // Frozen, the delay does not run out however long it takes.
    let sponge = |c: &TestClient| c.block_at(3, 63, 0) == state("sponge");
    stays(&mut ann, u64::from(DELAY) * 50 + 500, sponge).await;

    steps(&instance, &mut ann, DELAY - 1).await;
    assert_blocks(&ann, &[([3, 63, 0], state("sponge"))]);

    stats.pace().step_block_ticks();
    becomes(&mut ann, [3, 63, 0], state("gold_block")).await;
    instance.shutdown().await;
}
