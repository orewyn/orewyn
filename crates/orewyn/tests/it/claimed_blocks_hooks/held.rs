//! A player who holds an item in use on a claimed block
//! ([ADR-2117](../../../../../docs/adr/ADR-2117-a-plugin-holds-an-item-in-use-on-a-block.md)).

use std::time::Instant;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, EntityDataValue, InteractionHand};
use orewyn::tools::testclient::TestClient;

use super::{AT, logged, set, start_in};
use crate::common::building::{joined, seen_until_ack, state_of};
use crate::common::inventory::{Player, some};
use crate::common::logs;
use crate::common::movement::PATIENCE;
use crate::common::plugins::Dir;
use crate::common::setups::caught_up;
use crate::common::worlds::{seen, stays};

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

/// Waits until `client` sees the other player's hand flags as `want`.
async fn sees_flags(client: &mut TestClient, want: i8) {
    let deadline = Instant::now() + PATIENCE;
    while hand_flags(client) != Some(want) && Instant::now() < deadline {
        seen(client, 100).await;
    }
    assert_eq!(hand_flags(client), Some(want), "others see the use");
}

/// Ann with a brush on the claimed sponge, and Bob who watches her.
async fn brushing() -> (Dir, Instance, Player, TestClient) {
    let (dir, instance, ann) = start_in("survival", "sponge", "\"held-use\"").await;
    let mut ann = Player::new(ann);
    let mut bob = joined(&instance, "Bob").await;
    set(&instance, AT, "sponge");
    instance.command("give Ann brush");
    ann.client.look(AT_LOOK.0, AT_LOOK.1).await.unwrap();
    let [x, y, z] = AT;
    let sponge = state_of("sponge");
    ann.until(|ann| {
        ann.own.at(HOTBAR_SLOT) == some("brush", 1) && ann.client.block_at(x, y, z) == sponge
    })
    .await;
    ann.client
        .use_item_on(AT, BlockFace::North, 1)
        .await
        .unwrap();
    logged(&mut ann.client, "crops holds a brush").await;
    sees_flags(&mut bob, 1).await;
    logged(&mut ann.client, "crops brushes 2 63 3 side 2 tick 1").await;
    (dir, instance, ann, bob)
}

#[tokio::test]
async fn a_held_use_of_a_claimed_block_steps_wears_the_item_and_ends_on_release() {
    let (_dir, instance, mut ann, mut bob) = brushing().await;
    // Ann reads for herself, so that she keeps what the window is told.
    let worn = |ann: &Player| {
        let brush = ann.own.slots.iter().find(|(slot, _)| *slot == HOTBAR_SLOT);
        brush.map(|s| s.1.damage)
    };
    ann.until(|ann| {
        logs::has_line(&["crops brushes 2 63 3 side 2 tick 10"]) && worn(ann) == Some(1)
    })
    .await;
    assert!(logs::has_line(&["crops brushes 2 63 3 side 2 tick 10"]));
    assert_eq!(worn(&ann), Some(1), "{:?}", ann.own);
    ann.client.release_use_item(2).await.unwrap();
    logged(
        &mut ann.client,
        "crops let go of minecraft:brush after true",
    )
    .await;
    sees_flags(&mut bob, 0).await;
    instance.shutdown().await;
}

/// A client sends the off hand after a main-hand click, which must not end the hold.
#[tokio::test]
async fn a_click_of_the_off_hand_leaves_a_held_use_alone() {
    let (_dir, instance, mut ann, mut bob) = brushing().await;
    instance.command("item replace entity Ann weapon.offhand with torch");
    caught_up(&instance, &mut ann, "Ann").await;
    let off = InteractionHand::OffHand;
    let face = BlockFace::North;
    ann.client.use_hand_on(off, AT, face, 0.5, 2).await.unwrap();
    seen_until_ack(&mut ann.client, 2).await;
    ann.stays(500, |_| !logs::has_line(&["crops let go"])).await;
    stays(&mut bob, 300, |bob| hand_flags(bob) == Some(1)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_held_use_ends_when_the_player_looks_away() {
    let (_dir, instance, mut ann, mut bob) = brushing().await;
    ann.client.look(90.0, 0.0).await.unwrap();
    logged(&mut ann.client, "crops let go of minecraft:brush").await;
    sees_flags(&mut bob, 0).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_held_use_ends_when_the_player_changes_the_item() {
    let (_dir, instance, mut ann, mut bob) = brushing().await;
    ann.client.select_slot(1).await.unwrap();
    logged(&mut ann.client, "crops let go of minecraft:brush").await;
    sees_flags(&mut bob, 0).await;
    instance.shutdown().await;
}
