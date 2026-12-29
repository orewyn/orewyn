//! A player who holds an item in use on a claimed block
//! ([ADR-2117](../../../../../docs/adr/ADR-2117-a-plugin-holds-an-item-in-use-on-a-block.md)).

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, EntityDataValue, InteractionHand};
use orewyn::tools::testclient::TestClient;

use super::{AT, logged, set, start_in};
use crate::common::building::joined;
use crate::common::inventory::Player;
use crate::common::logs;
use crate::common::plugins::Dir;
use crate::common::worlds::seen;

/// The first hotbar slot of the inventory window.
const HOTBAR_SLOT: usize = 36;

/// The yaw and pitch from the eyes of a player at the spawn point to the block at [`AT`].
const AT_LOOK: (f32, f32) = (-33.7, 17.3);

/// The hand flags of the only other player that `client` shows: 1 for a use, 2 for the off hand.
fn hand_flags(client: &TestClient) -> Option<i8> {
    match client.entities().next()?.metadata.get(&8)? {
        EntityDataValue::Byte { value } => Some(*value),
        _ => None,
    }
}

/// Ann with a brush on the claimed sponge, and Bob who watches her.
async fn brushing() -> (Dir, Instance, Player, TestClient) {
    let (dir, instance, ann) = start_in("survival", "sponge", "\"held-use\"").await;
    let mut ann = Player::new(ann);
    let mut bob = joined(&instance, "Bob").await;
    set(&instance, AT, "sponge");
    instance.command("give Ann brush");
    ann.client.look(AT_LOOK.0, AT_LOOK.1).await.unwrap();
    ann.wait(600).await;
    seen(&mut bob, 100).await;
    ann.client
        .use_item_on(AT, BlockFace::North, 1)
        .await
        .unwrap();
    logged(&mut ann.client, "crops holds a brush").await;
    seen(&mut bob, 300).await;
    assert_eq!(hand_flags(&bob), Some(1), "others see the use");
    logged(&mut ann.client, "crops brushes 2 63 3 side 2 tick 1").await;
    (dir, instance, ann, bob)
}

#[tokio::test]
async fn a_held_use_of_a_claimed_block_steps_wears_the_item_and_ends_on_release() {
    let (_dir, instance, mut ann, mut bob) = brushing().await;
    // Ann reads for herself, so that she keeps what the window is told.
    ann.wait(1_000).await;
    assert!(logs::has_line(&["crops brushes 2 63 3 side 2 tick 10"]));
    let brush = ann.own.slots.iter().find(|(slot, _)| *slot == HOTBAR_SLOT);
    assert_eq!(brush.map(|s| s.1.damage), Some(1), "{:?}", ann.own);
    ann.client.release_use_item(2).await.unwrap();
    logged(
        &mut ann.client,
        "crops let go of minecraft:brush after true",
    )
    .await;
    seen(&mut bob, 300).await;
    assert_eq!(hand_flags(&bob), Some(0));
    instance.shutdown().await;
}

/// A client sends the off hand after a main-hand click, which must not end the hold.
#[tokio::test]
async fn a_click_of_the_off_hand_leaves_a_held_use_alone() {
    let (_dir, instance, mut ann, mut bob) = brushing().await;
    instance.command("item replace entity Ann weapon.offhand with torch");
    ann.wait(300).await;
    let off = InteractionHand::OffHand;
    let face = BlockFace::North;
    ann.client.use_hand_on(off, AT, face, 0.5, 2).await.unwrap();
    ann.wait(500).await;
    assert!(!logs::has_line(&["crops let go"]), "{:#?}", logs::lines());
    seen(&mut bob, 300).await;
    assert_eq!(hand_flags(&bob), Some(1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_held_use_ends_when_the_player_looks_away() {
    let (_dir, instance, mut ann, mut bob) = brushing().await;
    ann.client.look(90.0, 0.0).await.unwrap();
    logged(&mut ann.client, "crops let go of minecraft:brush").await;
    seen(&mut bob, 300).await;
    assert_eq!(hand_flags(&bob), Some(0));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_held_use_ends_when_the_player_changes_the_item() {
    let (_dir, instance, mut ann, mut bob) = brushing().await;
    ann.client.select_slot(1).await.unwrap();
    logged(&mut ann.client, "crops let go of minecraft:brush").await;
    seen(&mut bob, 300).await;
    assert_eq!(hand_flags(&bob), Some(0));
    instance.shutdown().await;
}
