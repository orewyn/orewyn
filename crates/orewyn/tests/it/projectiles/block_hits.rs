//! A block that no plugin claims does nothing when a projectile hits it (issue #3380).

use crate::common::scene;
use crate::common::scene_fight;
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use super::{removed, throw};
use crate::bows::shoot;
use crate::common::{self, inventory::Player};
use crate::enchanted_tools::{ann, equip};
use common::building::{state, world};
use common::worlds::{entity_kind, others_until};

/// The block due south of Ann, level with their eyes.
const AT: [i32; 3] = [0, 64, 3];
/// The first hotbar slot in the player's window.
const HAND: i16 = 36;
/// Numbers in the enchantment registry.
const FLAME: i32 = 12;

/// Ann looking at `block`, in creative.
async fn before(block: &str) -> (Instance, Player) {
    // No random tick: it would grow a chorus flower into a plant.
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    scene::gamerule(&instance, "random_tick_speed", 0);
    let mut ann = ann(&instance).await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    // Pointed dripstone falls without a block to stand on.
    scene::block(&instance, [0, 63, 3], "stone");
    scene::block(&instance, [0, 64, 3], block);
    ann.until(|a| there(&a.client) != state("air")).await;
    (instance, ann)
}

fn there(client: &TestClient) -> Option<u32> {
    client.block_at(AT[0], AT[1], AT[2])
}

/// Throws a snowball due south, level, after what the instance was told before.
async fn snowball(instance: &Instance, ann: &mut Player, sequence: i32) {
    scene::stack(instance, "Ann", "snowball");
    scene_fight::done(instance, &mut ann.client).await;
    throw(&mut ann.client, (0.0, 0.0), sequence).await;
}

/// Waits until what was thrown is gone.
async fn gone(ann: &mut Player) {
    let got = others_until(&mut ann.client, |got| got.iter().any(removed)).await;
    assert!(got.iter().any(removed), "{got:?}");
}

/// Shoots the block with an arrow, on fire if the bow has `flame`.
async fn arrow(instance: &Instance, ann: &mut Player, flame: bool, pitch: f32) {
    let level = i32::from(flame);
    equip(instance, ann, HAND, "bow", (FLAME, level), 0).await;
    scene::stack(instance, "Ann", "arrow");
    scene_fight::done(instance, &mut ann.client).await;
    shoot(&mut ann.client, (0.0, pitch), 1100).await;
}

#[tokio::test]
async fn a_burning_arrow_primes_no_tnt() {
    let (instance, mut ann) = before("tnt").await;
    let tnt = there(&ann.client);
    arrow(&instance, &mut ann, true, 0.0).await;
    let kind = entity_kind("arrow");
    ann.until(|a| a.client.entities().any(|e| e.kind == kind))
        .await;
    ann.stays(1200, |a| there(&a.client) == tnt).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_snowball_breaks_no_chorus_flower() {
    let (instance, mut ann) = before("stone").await;
    scene::block(&instance, [0, 63, 3], "end_stone");
    scene::block(&instance, [0, 64, 3], "chorus_flower");
    let flower = common::building::state_of("chorus_flower");
    ann.until(|a| there(&a.client) == flower).await;
    snowball(&instance, &mut ann, 1).await;
    gone(&mut ann).await;
    ann.stays(1200, |a| there(&a.client) == flower).await;
    instance.shutdown().await;
}
