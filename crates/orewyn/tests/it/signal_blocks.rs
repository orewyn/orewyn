//! Note blocks, bells, copper bulbs and trapped chests, as a second player sees and hears
//! them.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use crate::sounds::{heard, id, sound};
use common::building::{dig, joined, start, state_of, world};
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, PlayerActionKind, SoundSource,
};
use orewyn::tools::testclient::{Seen, TestClient};

const AT: [i32; 3] = [3, 63, 2];
const UNDER: [i32; 3] = [3, 62, 2];
const POS: (i32, i32, i32) = (3, 63, 2);
const MIDDLE: (f64, f64, f64) = (3.5, 63.5, 2.5);
/// The hotbar slot that stays empty.
const EMPTY: i16 = 8;

/// Ann acts and Bob listens.
async fn two() -> (Instance, TestClient, TestClient) {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.select_slot(EMPTY).await.unwrap();
    let _ = heard(&mut ann).await;
    let _ = heard(&mut bob).await;
    (instance, ann, bob)
}

async fn becomes(client: &mut TestClient, [x, y, z]: [i32; 3], want: &str) {
    let want = state_of(want);
    for _ in 0..50 {
        if client.block_at(x, y, z) == want {
            break;
        }
        seen(client, 100).await;
    }
    assert_eq!(client.block_at(x, y, z), want, "at {x} {y} {z}");
}

/// What a player gets of one note of a note block over gold.
fn note(number: f32) -> [Seen; 2] {
    let pitch = ((number - 12.0) / 12.0).exp2();
    let bell = id("minecraft:sound_event", "block.note_block.bell");
    let block = id("minecraft:block", "note_block");
    [
        Seen::Sound(bell, MIDDLE, 3.0, pitch, SoundSource::Record),
        Seen::BlockEvent(POS, 0, 0, block),
    ]
}

fn assert_heard(got: &[Seen], want: &[Seen]) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    assert!(want.iter().all(|w| got.contains(w)), "{got:?} {want:?}");
}

#[tokio::test]
async fn others_hear_a_note_block_tuned_powered_hit_and_muted() {
    let (instance, mut ann, mut bob) = two().await;
    instance.command("setblock 3 63 2 note_block");
    // The block below picks the instrument, which the note block sees when it changes.
    instance.command("setblock 3 62 2 gold_block");
    becomes(&mut bob, AT, "note_block[instrument=bell]").await;

    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    assert_heard(&heard(&mut bob).await, &note(1.0));
    becomes(&mut bob, AT, "note_block[instrument=bell,note=1]").await;

    instance.command("setblock 2 63 2 redstone_block");
    assert_heard(&heard(&mut bob).await, &note(1.0));
    becomes(
        &mut bob,
        AT,
        "note_block[instrument=bell,note=1,powered=true]",
    )
    .await;
    instance.command("setblock 2 63 2 air");
    let _ = heard(&mut bob).await;

    instance.command("gamemode survival Ann");
    let _ = heard(&mut ann).await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, AT, 2).await;
    assert_heard(&heard(&mut bob).await, &note(1.0));
    dig(&mut ann, PlayerActionKind::AbortDestroyBlock, AT, 3).await;

    instance.command("setblock 3 64 2 stone");
    let _ = heard(&mut bob).await;
    ann.use_item_on(AT, BlockFace::North, 4).await.unwrap();
    becomes(&mut bob, AT, "note_block[instrument=bell,note=2]").await;
    assert_eq!(heard(&mut bob).await, []);
    assert_eq!(
        ann.block_at(UNDER[0], UNDER[1], UNDER[2]),
        state_of("gold_block")
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bell_rings_when_hit_on_its_side_or_powered() {
    let (instance, mut ann, mut bob) = two().await;
    instance.command("setblock 3 63 2 bell[attachment=floor,facing=east]");
    becomes(&mut bob, AT, "bell[attachment=floor,facing=east]").await;
    let _ = heard(&mut bob).await;
    let block = id("minecraft:block", "bell");
    let ring = |toward| {
        [
            sound("block.bell.use", MIDDLE, 2.0, 1.0),
            Seen::BlockEvent(POS, 1, toward, block),
        ]
    };

    // Too high on the side, and a side that it does not swing to.
    ann.use_item_on_at(AT, BlockFace::West, 0.9, 1)
        .await
        .unwrap();
    ann.use_item_on_at(AT, BlockFace::North, 0.5, 2)
        .await
        .unwrap();
    assert_eq!(heard(&mut bob).await, []);

    ann.use_item_on_at(AT, BlockFace::West, 0.5, 3)
        .await
        .unwrap();
    // West is 4 in vanilla's order of directions.
    assert_heard(&heard(&mut bob).await, &ring(4));

    instance.command("setblock 2 63 2 redstone_block");
    // Redstone swings it the way it faces, east.
    assert_heard(&heard(&mut bob).await, &ring(5));
    becomes(
        &mut bob,
        AT,
        "bell[attachment=floor,facing=east,powered=true]",
    )
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_copper_bulb_turns_over_on_each_pulse() {
    let (instance, _ann, mut bob) = two().await;
    instance.command("setblock 3 63 2 waxed_copper_bulb");
    becomes(&mut bob, AT, "waxed_copper_bulb").await;
    let _ = heard(&mut bob).await;
    let turns = [
        ("block.copper_bulb.turn_on", "true"),
        ("block.copper_bulb.turn_off", "false"),
    ];
    for (name, lit) in turns {
        instance.command("setblock 2 63 2 redstone_block");
        assert_eq!(heard(&mut bob).await, [sound(name, MIDDLE, 1.0, 1.0)]);
        becomes(
            &mut bob,
            AT,
            &format!("waxed_copper_bulb[lit={lit},powered=true]"),
        )
        .await;
        instance.command("setblock 2 63 2 air");
        becomes(&mut bob, AT, &format!("waxed_copper_bulb[lit={lit}]")).await;
        let _ = heard(&mut bob).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_trapped_chest_powers_what_is_beside_it_while_it_is_open() {
    const LAMP: [i32; 3] = [4, 63, 2];
    let (instance, mut ann, mut bob) = two().await;
    instance.command("setblock 3 63 2 trapped_chest");
    instance.command("setblock 4 63 2 redstone_lamp");
    becomes(&mut bob, LAMP, "redstone_lamp").await;

    ann.use_item_on(AT, BlockFace::Up, 1).await.unwrap();
    becomes(&mut bob, LAMP, "redstone_lamp[lit=true]").await;

    ann.others_for(Duration::from_millis(300)).await.unwrap();
    ann.close_menu().await.unwrap();
    becomes(&mut bob, LAMP, "redstone_lamp").await;

    // A player who is taken out of reach no longer has it open.
    ann.use_item_on(AT, BlockFace::Up, 2).await.unwrap();
    becomes(&mut bob, LAMP, "redstone_lamp[lit=true]").await;
    instance.command("tp Ann 30.5 63 0.5");
    becomes(&mut bob, LAMP, "redstone_lamp").await;
    instance.shutdown().await;
}
