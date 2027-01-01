//! What the block that a projectile hits does (issue #2895).

use crate::common::answers::seen_until;
use crate::common::scene;
use crate::common::scene_fight;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use super::{removed, throw};
use crate::bows::shoot;
use crate::common::{self, inventory::Player};
use crate::enchanted_tools::{ann, equip};
use crate::mobs_hurt::spawned;
use crate::sounds::{sound, varied};
use common::building::{passes, registry_id, state, state_of, world};
use common::worlds::{entity_kind, others_until};

/// The block due south of Ann, level with their eyes.
const AT: [i32; 3] = [0, 64, 3];
const MIDDLE: (f64, f64, f64) = (0.5, 64.5, 3.5);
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
async fn only_a_burning_arrow_primes_tnt() {
    let (instance, mut ann) = before("tnt").await;
    let tnt = there(&ann.client);
    arrow(&instance, &mut ann, false, 0.0).await;
    let kind = entity_kind("arrow");
    ann.until(|a| a.client.entities().any(|e| e.kind == kind))
        .await;
    ann.stays(800, |a| there(&a.client) == tnt).await;
    scene::kill(&instance, "@e[type=arrow]");
    arrow(&instance, &mut ann, true, 0.0).await;
    ann.until(|a| there(&a.client) == state("air")).await;
    assert_eq!(there(&ann.client), state("air"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_burning_arrow_lights_candles() {
    for (unlit, lit) in [
        ("candle[candles=4]", "candle[candles=4,lit=true]"),
        ("candle_cake", "candle_cake[lit=true]"),
    ] {
        let (instance, mut ann) = before(unlit).await;
        arrow(&instance, &mut ann, true, 6.0).await;
        passes(&mut ann.client, AT, lit).await;
        assert_eq!(there(&ann.client), state_of(lit), "{unlit}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_snowball_rings_a_bell() {
    let (instance, mut ann) = before("bell[attachment=floor,facing=north]").await;
    snowball(&instance, &mut ann, 1).await;
    let ring = sound("block.bell.use", MIDDLE, 2.0, 1.0);
    // Two is north in vanilla's order of directions.
    let swing = Seen::BlockEvent((0, 64, 3), 1, 2, registry_id("block", "bell"));
    let both = |got: &[Seen]| got.contains(&ring) && got.contains(&swing);
    let got = seen_until(&mut ann.client, both).await;
    assert!(got.contains(&ring), "{got:?}");
    assert!(got.contains(&swing), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_amethyst_block_chimes_when_hit() {
    let (instance, mut ann) = before("amethyst_block").await;
    snowball(&instance, &mut ann, 1).await;
    let chime = sound("block.amethyst_block.chime", MIDDLE, 1.0, 0.5);
    let chimed = |got: &[Seen]| varied(got.to_vec(), 0.5, 1.7).contains(&chime);
    let got = seen_until(&mut ann.client, chimed).await;
    assert!(varied(got.clone(), 0.5, 1.7).contains(&chime), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_snowball_breaks_a_chorus_flower_while_the_rule_holds() {
    let (instance, mut ann) = before("stone").await;
    scene::gamerule(&instance, "projectiles_can_break_blocks", false);
    scene::block(&instance, [0, 63, 3], "end_stone");
    scene::block(&instance, [0, 64, 3], "chorus_flower");
    passes(&mut ann.client, AT, "chorus_flower").await;
    let flower = there(&ann.client);
    snowball(&instance, &mut ann, 1).await;
    gone(&mut ann).await;
    ann.stays(1200, |a| there(&a.client) == flower).await;
    scene::gamerule(&instance, "projectiles_can_break_blocks", true);
    snowball(&instance, &mut ann, 2).await;
    let dropped = |got: &[Other]| !spawned(got, "item").is_empty();
    let got = others_until(&mut ann.client, dropped).await;
    passes(&mut ann.client, AT, "air").await;
    assert_eq!(there(&ann.client), state("air"));
    assert!(!spawned(&got, "item").is_empty(), "no drop: {got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_trident_breaks_pointed_dripstone_and_a_snowball_does_not() {
    let (instance, mut ann) = before("pointed_dripstone").await;
    let dripstone = there(&ann.client);
    snowball(&instance, &mut ann, 1).await;
    gone(&mut ann).await;
    ann.stays(1200, |a| there(&a.client) == dripstone).await;
    scene::clear(&instance, "Ann");
    scene::stack(&instance, "Ann", "trident");
    scene_fight::done(&instance, &mut ann.client).await;
    shoot(&mut ann.client, (0.0, 0.0), 700).await;
    ann.until(|a| there(&a.client) == state("air")).await;
    assert_eq!(there(&ann.client), state("air"));
    instance.shutdown().await;
}
