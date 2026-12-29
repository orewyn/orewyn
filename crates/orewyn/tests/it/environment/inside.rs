//! Cactus, wither roses, cauldrons and lily pads act on what is in them (issue #2901).

use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::{InteractionHand, PlayerActionKind};
use orewyn::tools::testclient::{Effected, Fought, Other, TestClient};

use crate::common::building::{HOTBAR, dig, item, joined, start, state, state_of, world};
use crate::common::worlds::{others_until, until};
use crate::environment::{hurt, standing, watch};
use crate::minecarts::{others, spawned};

/// The ID of Wither in the effect registry.
const WITHER: i32 = 19;

/// Waits until the client has the block state `want` at `at`.
async fn becomes(client: &mut TestClient, [x, y, z]: [i32; 3], want: Option<u32>) {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
    while client.block_at(x, y, z) != want {
        assert!(tokio::time::Instant::now() < deadline, "no {want:?}");
        others(client, 100).await;
    }
}

#[tokio::test]
async fn a_cactus_destroys_a_thrown_item() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    // A wall of cactus where the item flies.
    instance.command("setblock 2 62 0 sand");
    instance.command("setblock 2 63 0 cactus");
    instance.command("setblock 2 64 0 cactus");
    instance.command("give Ann diamond");
    ann.look(-90.0, 0.0).await.unwrap();
    others(&mut ann, 300).await;
    dig(&mut ann, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    let thrown = spawned(&got)[0].0;
    let removed = |got: &[Other]| {
        got.iter()
            .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&thrown)))
    };
    if !removed(&got) {
        others_until(&mut ann, removed).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_wither_rose_withers() {
    let (instance, mut ann) = standing("survival").await;
    instance.command("setblock 0 63 0 wither_rose");
    let withered = |e: &Effected| matches!(e, Effected::Started { effect, duration: 40, .. } if *effect == WITHER);
    let read = async |c: &mut TestClient, time| c.effected_for(time).await;
    let got = until(&mut ann, read, |got| got.iter().any(withered)).await;
    assert!(got.iter().any(withered), "{got:?}");
    assert_eq!(hurt(&mut ann, 1).await.len(), 1);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_wither_rose_does_nothing_in_a_peaceful_world() {
    let (instance, mut ann) = standing("survival").await;
    instance.command("difficulty peaceful");
    instance.command("setblock 0 63 0 wither_rose");
    let got = watch(&mut ann, 1500).await;
    assert!(
        !got.iter().any(|f| matches!(f, Fought::Health(_))),
        "{got:?}"
    );
    instance.shutdown().await;
}

/// Sets Ann on fire, then puts `cauldron` around them, and waits until the flames are gone
/// and the block is `left`.
async fn put_out(cauldron: &str, left: Option<u32>) {
    let (instance, mut ann) = standing("survival").await;
    instance.command("setblock 0 63 0 fire");
    let mut got = Vec::new();
    while !got.contains(&Fought::Burning(true)) {
        got.extend(watch(&mut ann, 100).await);
    }
    instance.command(&format!("setblock 0 63 0 {cauldron}"));
    let mut got = Vec::new();
    while !got.contains(&Fought::Burning(false)) {
        got.extend(watch(&mut ann, 100).await);
    }
    becomes(&mut ann, [0, 63, 0], left).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_water_cauldron_puts_out_a_burning_player_and_loses_a_level() {
    let lower = state_of("water_cauldron[level=2]");
    put_out("water_cauldron[level=3]", lower).await;
    put_out("water_cauldron[level=1]", state("cauldron")).await;
}

#[tokio::test]
async fn a_powder_snow_cauldron_puts_out_a_burning_player_and_melts() {
    let water = state_of("water_cauldron[level=2]");
    put_out("powder_snow_cauldron[level=3]", water).await;
}

#[tokio::test]
async fn a_boat_breaks_a_lily_pad() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("fill 2 62 -4 14 62 4 minecraft:water");
    others(&mut ann, 500).await;
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (-90.0, 35.0), 1)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    let (_, (x, _, z)) = spawned(&got)[0];
    let (x, z) = (x.floor(), z.floor());
    instance.command(&format!("setblock {x} 63 {z} lily_pad"));
    #[allow(clippy::cast_possible_truncation, reason = "a block coordinate")]
    let pad = [x as i32, 63, z as i32];
    // The pad breaks in the tick that it appears in, and drops as an item.
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    assert!(!spawned(&got).is_empty(), "no dropped pad: {got:?}");
    becomes(&mut ann, pad, state("air")).await;
    instance.shutdown().await;
}
