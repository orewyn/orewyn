//! The other hooks of claimed blocks: `test:crops` answers each with a block of its own above
//! the claimed one, which a client sees
//! ([ADR-0561](../../../../docs/adr/ADR-0561-plugins-give-blocks-their-behaviour.md)).

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, EntityDataValue, InteractionHand};
use orewyn::tools::testclient::TestClient;

use crate::common::building::{joined, passes, place, start_plugins, world};
use crate::common::inventory::Player;
use crate::common::logs;
use crate::common::plugins::{Dir, stage};
use crate::common::worlds::seen;
use crate::environment::teleported;

/// Where the claimed block goes, and the blocks above and beside it.
const AT: [i32; 3] = [2, 63, 3];
const ABOVE: [i32; 3] = [2, 64, 3];
/// The first hotbar slot of the inventory window.
const HOTBAR_SLOT: usize = 36;

/// An instance in which `test:crops` claims `hooks` of `block`, with a client in it.
async fn start(block: &str, hooks: &str) -> (Dir, Instance, TestClient) {
    start_in("creative", block, hooks).await
}

/// [`start`] in the game mode `mode`.
async fn start_in(mode: &str, block: &str, hooks: &str) -> (Dir, Instance, TestClient) {
    logs::capture();
    let manifest = format!(
        "id = \"test:crops\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:log/write\", \"host:players/state\"]\n\
         [blocks]\n\"minecraft:{block}\" = [{hooks}]\n"
    );
    let dir = stage(&[("orewyn_test_crops", &[manifest])]);
    let extra = format!("{}[tick]\nrandom-tick-speed = 0\n", world(mode, 0.5, None));
    let instance = start_plugins(&dir, &extra).await;
    let client = joined(&instance, "Ann").await;
    // Random ticks start only now: their load can keep the chunks from the joining player.
    instance.command("gamerule random_tick_speed 4096");
    (dir, instance, client)
}

/// Waits for a log line that holds `text`, while the client keeps reading.
async fn logged(client: &mut TestClient, text: &str) {
    for _ in 0..300 {
        if logs::has_line(&[text]) {
            return;
        }
        seen(client, 100).await;
    }
    panic!("no `{text}` in {:#?}", logs::lines());
}

fn set(instance: &Instance, [x, y, z]: [i32; 3], block: &str) {
    instance.command(&format!("setblock {x} {y} {z} {block}"));
}

#[tokio::test]
async fn a_claimed_block_gets_the_tick_that_its_plugin_scheduled() {
    let (_dir, instance, mut ann) = start("sponge", "\"random-tick\", \"scheduled-tick\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, ABOVE, "gold_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_block_hears_of_a_changed_neighbour() {
    let (_dir, instance, mut ann) = start("sponge", "\"neighbour-change\"").await;
    set(&instance, AT, "sponge");
    set(&instance, [3, 63, 3], "stone");
    passes(&mut ann, ABOVE, "iron_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_block_is_told_to_take_its_shape() {
    let (_dir, instance, mut ann) = start("sponge", "\"shape\"").await;
    set(&instance, AT, "sponge");
    set(&instance, [3, 63, 3], "stone");
    passes(&mut ann, ABOVE, "diamond_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_block_hears_that_it_was_placed() {
    let (_dir, instance, mut ann) = start("sponge", "\"placing\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, ABOVE, "emerald_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_block_hears_that_it_was_removed() {
    let (_dir, instance, mut ann) = start("sponge", "\"removing\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, AT, "sponge").await;
    set(&instance, AT, "air");
    passes(&mut ann, ABOVE, "lapis_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_entity_in_a_claimed_block_is_seen() {
    let (_dir, instance, mut ann) = start("cobweb", "\"entity-contact\"").await;
    instance.command("tp Ann 2.5 63 3.5");
    set(&instance, AT, "cobweb");
    passes(&mut ann, ABOVE, "redstone_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_use_of_a_claimed_block_raises_a_block_event_in_the_same_tick() {
    let (_dir, instance, mut ann) = start("sponge", "\"use\", \"block-event\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, AT, "sponge").await;
    place(&mut ann, "honeycomb", AT, 1).await;
    passes(&mut ann, ABOVE, "coal_block").await;
    place(&mut ann, "stick", AT, 2).await;
    passes(&mut ann, AT, "air").await;
    instance.shutdown().await;
}

/// Drops Ann from `height` onto the block under `[0.5, 64, 0.5]`.
async fn drop_ann(instance: &Instance, ann: &mut TestClient, height: f64) {
    teleported(instance, ann, height).await;
    ann.move_in_air(0.5, height - 1.0, 0.5).await.unwrap();
    ann.move_to(0.5, 64.0, 0.5).await.unwrap();
}

#[tokio::test]
async fn a_claimed_block_feels_a_player_step_and_fall_on_it() {
    const UNDER: [i32; 3] = [0, 63, 0];
    let (_dir, instance, mut ann) =
        start_in("survival", "sponge", "\"step-on\", \"fall-on\"").await;
    teleported(&instance, &mut ann, 68.0).await;
    set(&instance, UNDER, "sponge");
    passes(&mut ann, UNDER, "sponge").await;
    drop_ann(&instance, &mut ann, 68.0).await;
    logged(&mut ann, "crops felt Ann fall 4").await;
    logged(&mut ann, "crops felt a step of Ann").await;
    drop_ann(&instance, &mut ann, 72.0).await;
    passes(&mut ann, UNDER, "air").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_block_feels_a_mob_step_and_fall_on_it() {
    let (_dir, instance, mut ann) = start("sponge", "\"step-on\", \"fall-on\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, AT, "sponge").await;
    instance.command("summon pig 2.5 68 3.5");
    logged(&mut ann, "crops felt pig fall 4").await;
    logged(&mut ann, "crops felt a step of pig").await;
    instance.command("summon pig 2.5 72 3.5");
    passes(&mut ann, AT, "air").await;
    instance.shutdown().await;
}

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
