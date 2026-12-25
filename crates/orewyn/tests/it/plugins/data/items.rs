//! Values through what happens to their owner: an item that is dropped, picked up, split and
//! stacked, a block that a piston moves, and a read of the wrong kind (ADR i0800).

use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, PlayerActionKind};

use super::{ALL, Player, say, start};
use crate::common::building::{assert_blocks, dig, state_of};
use crate::common::worlds::seen;

/// The first slot of the hotbar in the player's own window.
const FIRST: i16 = 36;

async fn right_click(ann: &mut Player, slot: i16) {
    ann.click(0, slot, 1, ContainerInput::Pickup).await;
    ann.wait(300).await;
}

async fn left_click(ann: &mut Player, slot: i16) {
    ann.pick(slot).await;
    ann.wait(300).await;
}

#[tokio::test]
async fn an_item_keeps_every_value_when_dropped_picked_up_split_and_stacked() {
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start(&save.path().join("world")).await;
    let held = |counts: &[u8]| {
        let stacks: Vec<String> = counts.iter().map(|n| format!("{n}x[{ALL}]")).collect();
        stacks.join(" ")
    };
    say(&mut ann, "full").await;
    assert_eq!(say(&mut ann, "holds").await, held(&[4]));

    dig(
        &mut ann.client,
        PlayerActionKind::DropAllItems,
        [0, 0, 0],
        0,
    )
    .await;
    ann.wait(100).await;
    assert_eq!(say(&mut ann, "holds").await, "");
    // It lies a few blocks ahead, where Ann walks to it.
    for z in 1..=5 {
        ann.client
            .move_to(0.5, 63.0, f64::from(z) + 0.5)
            .await
            .unwrap();
        ann.wait(600).await;
    }
    assert_eq!(say(&mut ann, "holds").await, held(&[4]));

    right_click(&mut ann, FIRST).await;
    left_click(&mut ann, FIRST + 1).await;
    assert_eq!(say(&mut ann, "holds").await, held(&[2, 2]));

    left_click(&mut ann, FIRST + 1).await;
    left_click(&mut ann, FIRST).await;
    assert_eq!(say(&mut ann, "holds").await, held(&[4]));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_block_that_a_piston_moves_loses_its_values() {
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start(&save.path().join("world")).await;
    instance.command("setblock 4 63 4 gold_block");
    ann.wait(500).await;
    say(&mut ann, "gmark").await;
    assert_eq!(say(&mut ann, "gread").await, "[Some(1), None]");

    instance.command("setblock 3 63 4 piston[facing=east]");
    instance.command("setblock 2 63 4 redstone_block");
    seen(&mut ann.client, 1000).await;
    assert_blocks(&ann.client, &[([5, 63, 4], state_of("gold_block"))]);
    assert_eq!(say(&mut ann, "gread").await, "[None, None]");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_read_of_another_kind_or_of_no_value_gets_nothing() {
    let save = tempfile::tempdir().unwrap();
    let (instance, mut ann, _dir) = start(&save.path().join("world")).await;
    say(&mut ann, "set").await;
    assert_eq!(say(&mut ann, "mistype").await, "None None None");
    instance.shutdown().await;
}
