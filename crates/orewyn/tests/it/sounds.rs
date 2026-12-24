//! The sounds and block effects of what players do, at vanilla's range (issues 408 and 477).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{HOTBAR, dig, joined, place, start, state, state_of, world};
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, PlayerActionKind, SoundSource,
};
use orewyn::tools::testclient::{Seen, TestClient};

const FLOOR: [i32; 3] = [2, 62, 0];
const PLACED: [i32; 3] = [2, 63, 0];
const AT: (i32, i32, i32) = (2, 63, 0);
const MIDDLE: (f64, f64, f64) = (2.5, 63.5, 0.5);

/// The protocol ID of an entry of a registry of the data generator.
pub fn id(registry: &str, name: &str) -> i32 {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/reports/registries.json"
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let id = &report[registry]["entries"][format!("minecraft:{name}")]["protocol_id"];
    i32::try_from(id.as_i64().unwrap()).unwrap()
}

pub fn sound(name: &str, at: (f64, f64, f64), volume: f32, pitch: f32) -> Seen {
    let id = id("minecraft:sound_event", name);
    Seen::Sound(id, at, volume, pitch, SoundSource::Block)
}

/// Checks that the pitch of each sound is in vanilla's random range and sets it to the lowest,
/// so that the rest compares exactly.
pub fn varied(mut got: Vec<Seen>, low: f32, high: f32) -> Vec<Seen> {
    for seen in &mut got {
        if let Seen::Sound(.., pitch, _) = seen {
            assert!((low..=high).contains(pitch), "pitch {pitch}");
            *pitch = low;
        }
    }
    got
}

fn broke(pos: (i32, i32, i32), block: Option<u32>) -> Seen {
    let data = i32::try_from(block.unwrap()).unwrap();
    Seen::LevelEvent(2001, pos, data, false)
}

/// Only the sounds, level events and block events of what a client saw.
pub async fn heard(client: &mut TestClient) -> Vec<Seen> {
    let mut got = seen(client, 500).await;
    got.retain(|s| {
        matches!(
            s,
            Seen::Sound(..) | Seen::LevelEvent(..) | Seen::BlockEvent(..)
        )
    });
    got
}

/// Ann acts, Bob stands beside them and Carl 30 blocks away.
async fn three(instance: &Instance) -> [TestClient; 3] {
    let ann = joined(instance, "Ann").await;
    let bob = joined(instance, "Bob").await;
    let mut carl = joined(instance, "Carl").await;
    instance.command("tp Carl 32.5 63 0.5");
    let _ = seen(&mut carl, 500).await;
    [ann, bob, carl]
}

async fn click(client: &mut TestClient, at: [i32; 3], sequence: i32) {
    client.select_slot(8).await.unwrap();
    client
        .use_item_on(at, BlockFace::Up, sequence)
        .await
        .unwrap();
}

pub async fn start_three() -> (Instance, [TestClient; 3]) {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut players = three(&instance).await;
    for p in &mut players {
        let _ = heard(p).await;
    }
    (instance, players)
}

#[tokio::test]
async fn others_hear_a_block_placed_and_broken_and_the_builder_does_not() {
    let (instance, [mut ann, mut bob, mut carl]) = start_three().await;
    place(&mut ann, "stone", FLOOR, 1).await;
    assert_eq!(
        heard(&mut bob).await,
        [sound("block.stone.place", MIDDLE, 1.0, 0.8)]
    );
    // A sound of volume 1 carries 16 blocks.
    assert_eq!(heard(&mut carl).await, []);
    assert_eq!(heard(&mut ann).await, []);

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, PLACED, 2).await;
    // A level event carries 64 blocks.
    for other in [&mut bob, &mut carl] {
        assert_eq!(heard(other).await, [broke(AT, state("stone"))]);
    }
    assert_eq!(heard(&mut ann).await, []);
    instance.shutdown().await;
}

#[tokio::test]
async fn others_hear_a_door_open_close_and_break() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    place(&mut ann, "oak_door", FLOOR, 1).await;
    let _ = heard(&mut bob).await;
    let door = |name: &str| sound(name, MIDDLE, 1.0, 0.9);
    let mut pitches = Vec::new();
    let turns = ["open", "close", "open", "close"];
    for (sequence, turn) in (2..).zip(turns) {
        click(&mut ann, PLACED, sequence).await;
        let got = heard(&mut bob).await;
        pitches.extend(got.iter().filter_map(|s| match s {
            Seen::Sound(.., pitch, _) => Some(pitch.to_bits()),
            _ => None,
        }));
        let name = format!("block.wooden_door.{turn}");
        assert_eq!(varied(got, 0.9, 1.0), [door(&name)]);
    }
    pitches.dedup();
    assert!(pitches.len() > 1, "the pitch is random: {pitches:?}");
    assert_eq!(heard(&mut ann).await, []);

    ann.set_creative_slot(HOTBAR, -1).await.unwrap();
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, PLACED, 6).await;
    let got = heard(&mut bob).await;
    assert_eq!(got.len(), 2, "both halves: {got:?}");
    assert_eq!(heard(&mut ann).await, []);
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_and_hear_a_chest_lid() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    place(&mut ann, "chest", FLOOR, 1).await;
    let _ = heard(&mut bob).await;
    let chest = id("minecraft:block", "chest");
    let lid = |viewers, name| {
        [
            Seen::BlockEvent(AT, 1, viewers, chest),
            sound(name, MIDDLE, 0.5, 0.9),
        ]
    };
    click(&mut ann, PLACED, 2).await;
    assert_eq!(
        varied(heard(&mut bob).await, 0.9, 1.0),
        lid(1, "block.chest.open")
    );
    // Leaving closes the screen.
    drop(ann);
    assert_eq!(
        varied(heard(&mut bob).await, 0.9, 1.0),
        lid(0, "block.chest.close")
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn fire_lava_and_unsupported_blocks_are_heard() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    place(&mut ann, "flint_and_steel", FLOOR, 1).await;
    assert_eq!(
        varied(heard(&mut bob).await, 0.8, 1.2),
        [sound("item.flintandsteel.use", MIDDLE, 1.0, 0.8)]
    );

    instance.command("setblock 5 63 3 torch");
    instance.command("setblock 5 62 3 air");
    let got = heard(&mut bob).await;
    assert_eq!(got, [broke((5, 63, 3), state_of("torch"))]);

    instance.command("setblock 4 63 5 lava");
    instance.command("setblock 5 63 5 water");
    let got = heard(&mut bob).await;
    let fizz = Seen::LevelEvent(1501, (4, 63, 5), 0, false);
    assert!(got.contains(&fizz), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_large_chest_moves_both_lids_with_one_sound() {
    let (instance, [mut ann, mut bob, _carl]) = start_three().await;
    place(&mut ann, "chest", FLOOR, 1).await;
    place(&mut ann, "chest", [3, 62, 0], 2).await;
    let _ = heard(&mut bob).await;
    click(&mut ann, PLACED, 3).await;
    let got = varied(heard(&mut bob).await, 0.9, 1.0);
    let lids = got.iter().filter(|s| matches!(s, Seen::BlockEvent(..)));
    assert_eq!(lids.count(), 2, "{got:?}");
    let between = sound("block.chest.open", (3.0, 63.5, 0.5), 0.5, 0.9);
    assert!(got.contains(&between), "{got:?}");
    assert_eq!(got.len(), 3, "{got:?}");
    instance.shutdown().await;
}
