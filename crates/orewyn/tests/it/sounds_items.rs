//! The sounds of buckets, bone meal and blocks that a tick removes (issue 477).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;
use crate::sounds::{heard, id, sound, start_three, varied};

use common::building::{HOTBAR, item, joined, place, start, state_of, world};
use common::worlds::seen;
use orewyn::tools::testclient::protocol::generated::types::{InteractionHand, SoundSource};
use orewyn::tools::testclient::{Seen, TestClient};

/// The water goes on the floor under Ann.
const UNDER: (f64, f64, f64) = (0.5, 63.5, 0.5);
/// Where Ann stands.
const ANN: (f64, f64, f64) = (0.5, 63.0, 0.5);
/// Straight down.
const DOWN: (f32, f32) = (0.0, 90.0);

/// Ann uses the item named `name` in the air, looking to `look`.
async fn pour(client: &mut TestClient, name: &str, look: (f32, f32), sequence: i32) {
    client.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    client
        .use_item(InteractionHand::MainHand, look, sequence)
        .await
        .unwrap();
}

/// A sound that a player makes, from where they stand.
fn by_ann(name: &str) -> Seen {
    let id = id("minecraft:sound_event", name);
    Seen::Sound(id, ANN, 1.0, 1.0, SoundSource::Player)
}

fn level(event: i32, pos: (i32, i32, i32), data: i32) -> Seen {
    Seen::LevelEvent(event, pos, data, false)
}

fn broke(pos: (i32, i32, i32), block: &str) -> Seen {
    let data = i32::try_from(state_of(block).unwrap()).unwrap();
    level(2001, pos, data)
}

#[tokio::test]
async fn others_hear_a_bucket_empty_and_fill() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    for (kind, fill, empty) in [
        ("water", "item.bucket.fill", "item.bucket.empty"),
        ("lava", "item.bucket.fill_lava", "item.bucket.empty_lava"),
    ] {
        pour(&mut ann, &format!("{kind}_bucket"), DOWN, 1).await;
        assert_eq!(heard(&mut bob).await, [sound(empty, UNDER, 1.0, 1.0)]);
        pour(&mut ann, "bucket", DOWN, 2).await;
        assert_eq!(heard(&mut bob).await, [by_ann(fill)]);
        // What flowed from the source drains before the next fluid.
        let _ = seen(&mut bob, 3000).await;
    }
    assert_eq!(heard(&mut ann).await, []);

    instance.command("setblock 0 63 0 powder_snow");
    let _ = heard(&mut bob).await;
    pour(&mut ann, "bucket", DOWN, 3).await;
    let snow = broke((0, 63, 0), "powder_snow");
    assert_eq!(
        heard(&mut bob).await,
        [snow.clone(), by_ann("item.bucket.fill_powder_snow")]
    );
    // The level event is for the one who did it too.
    assert_eq!(heard(&mut ann).await, [snow]);
    instance.shutdown().await;
}

#[tokio::test]
async fn others_hear_powder_snow_poured_from_a_bucket() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    place(&mut ann, "powder_snow_bucket", [2, 62, 0], 1).await;
    // Vanilla's `BlockItem` plays the bucket's sound lower than it was recorded.
    let poured = sound("item.bucket.empty_powder_snow", (2.5, 63.5, 0.5), 1.0, 0.8);
    assert_eq!(heard(&mut bob).await, [poured]);
    assert_eq!(heard(&mut ann).await, []);
    instance.shutdown().await;
}

#[tokio::test]
async fn others_hear_powder_snow_poured_from_a_dispenser() {
    let (instance, [_ann, mut bob, _carl]) = start_three().await;
    instance.command(
        "setblock 2 63 1 dispenser[facing=north]{Items:[{Slot:0b,id:\"minecraft:powder_snow_bucket\",count:1}]}",
    );
    let _ = heard(&mut bob).await;
    instance.command("setblock 2 63 2 redstone_block");
    let poured = sound("item.bucket.empty_powder_snow", (2.5, 63.5, 0.5), 1.0, 1.0);
    let got = heard(&mut bob).await;
    assert!(got.contains(&poured), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_what_lava_washes_away() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    instance.command("setblock 0 63 2 candle");
    let _ = heard(&mut bob).await;
    // Past the candle at the floor behind it, so the lava goes where the candle stands.
    pour(&mut ann, "lava_bucket", (14.04, 44.5), 1).await;
    let empty = sound("item.bucket.empty_lava", (0.5, 63.5, 2.5), 1.0, 1.0);
    assert_eq!(heard(&mut bob).await, [broke((0, 63, 2), "candle"), empty]);
    instance.shutdown().await;
}

#[tokio::test]
async fn water_boils_away_in_the_nether() {
    let nether = "type = \"minecraft:the_nether\"\n";
    // The test ground fills the Nether up to 126.
    let config = world("creative", 0.5, None).replace("63.0", "127.0") + nether;
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    for p in [&mut ann, &mut bob] {
        let _ = heard(p).await;
    }
    pour(&mut ann, "water_bucket", DOWN, 1).await;
    let got = varied(heard(&mut bob).await, 1.8, 3.4);
    assert_eq!(
        got,
        [sound("block.fire.extinguish", (0.5, 127.5, 0.5), 0.5, 1.8)]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn everyone_sees_bone_meal() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    instance.command("setblock 2 62 0 farmland");
    instance.command("setblock 2 63 0 wheat");
    let _ = heard(&mut bob).await;
    place(&mut ann, "bone_meal", [2, 63, 0], 1).await;
    for player in [&mut ann, &mut bob] {
        assert_eq!(heard(player).await, [level(1505, (2, 63, 0), 15)]);
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn everyone_hears_a_block_that_a_tick_removes() {
    let (instance, [_ann, mut bob, _carl]) = start_three().await;
    instance.command("setblock 4 62 4 sand");
    instance.command("setblock 4 63 4 cactus");
    let _ = heard(&mut bob).await;
    instance.command("setblock 4 62 4 stone");
    assert_eq!(heard(&mut bob).await, [broke((4, 63, 4), "cactus")]);
    instance.shutdown().await;
}
