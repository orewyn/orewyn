//! Claimed powder snow that puts out what burns: its plugin is told who, and the core melts
//! nothing.

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use crate::bows::shoot;
use crate::common::building::{joined, passes, start_plugins, state_of, world};
use crate::common::logs;
use crate::common::scene;
use crate::common::scene_fight;
use crate::common::setups::with_mobs;
use crate::common::worlds::{others_until, seen, stays};
use crate::enchanted_tools::{ann as shooter, equip};
use crate::environment::inside::burns;

use super::{claiming, logged, set, start_in};

/// In the air above the floor, where bodies are.
const SNOW: [i32; 3] = [2, 64, 3];
const INSIDE: [f64; 3] = [2.5, 64.0, 3.5];
/// The first hotbar slot in the player's window.
const HAND: i16 = 36;
/// Flame in the enchantment registry.
const FLAME: i32 = 12;

async fn claimed() -> (crate::common::plugins::Dir, Instance, TestClient) {
    start_in("survival", "powder_snow", "\"douse\"").await
}

/// The snow is still there after the plugin heard of it.
async fn snow_stays(client: &mut TestClient) {
    let [x, y, z] = SNOW;
    let snow = state_of("powder_snow");
    stays(client, 500, |c| c.block_at(x, y, z) == snow).await;
}

#[tokio::test]
async fn a_plugin_hears_which_player_its_powder_snow_put_out() {
    let (_dir, instance, mut ann) = claimed().await;
    set(&instance, SNOW, "fire");
    passes(&mut ann, SNOW, "fire").await;
    scene::teleport(&instance, "Ann", INSIDE);
    // A player catches fire only after a second in it.
    seen(&mut ann, 2000).await;
    set(&instance, SNOW, "powder_snow");
    passes(&mut ann, SNOW, "powder_snow").await;
    logged(&mut ann, "crops put out Ann at 2 64 3, may change it: true").await;
    snow_stays(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_hears_of_a_mob_and_that_it_may_not_change_blocks() {
    logs::capture();
    let dir = claiming("powder_snow", "\"douse\"");
    let config = with_mobs(&world("survival", 0.5, None));
    let instance = start_plugins(&dir, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    scene::gamerule(&instance, "mob_griefing", false);
    set(&instance, SNOW, "fire");
    passes(&mut ann, SNOW, "fire").await;
    scene::summon(&instance, "pig", INSIDE, "{NoAI:1b}");
    others_until(&mut ann, burns).await;
    set(&instance, SNOW, "powder_snow");
    passes(&mut ann, SNOW, "powder_snow").await;
    logged(
        &mut ann,
        "crops put out pig at 2 64 3, may change it: false",
    )
    .await;
    snow_stays(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_hears_of_a_burning_arrow_in_its_powder_snow() {
    const HIGH: [i32; 3] = [0, 65, 3];
    logs::capture();
    let dir = claiming("powder_snow", "\"douse\"");
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let mut ann = shooter(&instance).await;
    ann.client.move_to(0.5, 64.0, 0.5).await.unwrap();
    set(&instance, HIGH, "powder_snow");
    passes(&mut ann.client, HIGH, "powder_snow").await;
    equip(&instance, &mut ann, HAND, "bow", (FLAME, 1), 0).await;
    scene::stack(&instance, "Ann", "arrow");
    scene_fight::done(&instance, &mut ann.client).await;
    shoot(&mut ann.client, (0.0, 0.0), 1100).await;
    logged(
        &mut ann.client,
        "crops put out arrow at 0 65 3, may change it: true",
    )
    .await;
    let [x, y, z] = HIGH;
    let snow = state_of("powder_snow");
    stays(&mut ann.client, 500, |c| c.block_at(x, y, z) == snow).await;
    instance.shutdown().await;
}
