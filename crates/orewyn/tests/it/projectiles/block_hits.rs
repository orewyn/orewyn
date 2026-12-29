//! What the block that a projectile hits does (issue #2895).

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use super::throw;
use crate::bows::shoot;
use crate::common::clock::InGame;
use crate::common::{self, inventory::Player};
use crate::enchanted_tools::{ann, equip};
use crate::mobs_hurt::spawned;
use crate::sounds::{sound, varied};
use common::building::{registry_id, start_still, state, state_of};
use common::worlds::seen;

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
    let instance = start_still("creative").await;
    let mut ann = ann(&instance).await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command(&format!("setblock 0 64 3 {block}"));
    ann.wait(600).await;
    (instance, ann)
}

fn there(client: &TestClient) -> Option<u32> {
    client.block_at(AT[0], AT[1], AT[2])
}

async fn snowball(instance: &Instance, ann: &mut Player) -> Vec<Seen> {
    instance.command("give Ann snowball");
    ann.wait(400).await;
    throw(&mut ann.client, (0.0, 0.0), 1).await;
    seen(&mut ann.client, 1200).await
}

/// Shoots the block with an arrow, on fire if the bow has `flame`.
async fn arrow(instance: &Instance, ann: &mut Player, flame: bool, pitch: f32) {
    let level = i32::from(flame);
    equip(instance, ann, HAND, "bow", (FLAME, level), 0).await;
    instance.command("give Ann arrow");
    ann.wait(400).await;
    shoot(&mut ann.client, (0.0, pitch), 1100).await;
    ann.wait(800).await;
}

#[tokio::test]
async fn only_a_burning_arrow_primes_tnt() {
    let (instance, mut ann) = before("tnt").await;
    let tnt = there(&ann.client);
    arrow(&instance, &mut ann, false, 0.0).await;
    assert_eq!(there(&ann.client), tnt);
    instance.command("kill @e[type=arrow]");
    arrow(&instance, &mut ann, true, 0.0).await;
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
        assert_eq!(there(&ann.client), state_of(lit), "{unlit}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_snowball_rings_a_bell() {
    let (instance, mut ann) = before("bell[attachment=floor,facing=north]").await;
    let got = snowball(&instance, &mut ann).await;
    let ring = sound("block.bell.use", MIDDLE, 2.0, 1.0);
    assert!(got.contains(&ring), "{got:?}");
    // Two is north in vanilla's order of directions.
    let swing = Seen::BlockEvent((0, 64, 3), 1, 2, registry_id("block", "bell"));
    assert!(got.contains(&swing), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_amethyst_block_chimes_when_hit() {
    let (instance, mut ann) = before("amethyst_block").await;
    let got = snowball(&instance, &mut ann).await;
    let chime = sound("block.amethyst_block.chime", MIDDLE, 1.0, 0.5);
    assert!(varied(got.clone(), 0.5, 1.7).contains(&chime), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_snowball_breaks_a_chorus_flower_while_the_rule_holds() {
    let (instance, mut ann) = before("stone").await;
    instance.command("setblock 0 63 3 end_stone");
    instance.command("setblock 0 64 3 chorus_flower");
    instance.command("gamerule projectiles_can_break_blocks false");
    ann.wait(600).await;
    let flower = there(&ann.client);
    snowball(&instance, &mut ann).await;
    assert_eq!(there(&ann.client), flower);
    instance.command("gamerule projectiles_can_break_blocks true");
    instance.command("give Ann snowball");
    ann.wait(400).await;
    throw(&mut ann.client, (0.0, 0.0), 2).await;
    let got = ann.client.others_in(std::time::Duration::from_millis(1200));
    let got = got.await.unwrap();
    assert_eq!(there(&ann.client), state("air"));
    assert!(!spawned(&got, "item").is_empty(), "no drop: {got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_trident_breaks_pointed_dripstone_and_a_snowball_does_not() {
    let (instance, mut ann) = before("pointed_dripstone").await;
    let dripstone = there(&ann.client);
    snowball(&instance, &mut ann).await;
    assert_eq!(there(&ann.client), dripstone);
    instance.command("clear Ann");
    instance.command("give Ann trident");
    ann.wait(600).await;
    shoot(&mut ann.client, (0.0, 0.0), 700).await;
    ann.wait(800).await;
    assert_eq!(there(&ann.client), state("air"));
    instance.shutdown().await;
}
