//! The crafter in a running instance: a player switches its slots, sees what it makes, and
//! hears it craft.

use crate::common;
use crate::common::recipes;

use common::building::{joined, start, state_of, world};
use common::clicks::game_mode;
use common::inventory::{Player, some};
use common::worlds::{nothing_for, until};
use orewyn::tools::testclient::{Seen, TestClient};

const CRAFTER: [i32; 3] = [2, 63, 0];
/// The data slot of the signal, after the nine of the slots.
const POWERED: i16 = 9;
/// The slot of the screen that shows what the grid makes.
const RESULT: usize = 45;

/// The level event of the crafter that `seen` is.
fn event(seen: &Seen) -> Option<i32> {
    match seen {
        Seen::LevelEvent(event, (2, 63, 0), _, _) => Some(*event),
        _ => None,
    }
}

/// Waits until the client sees the crafter.
async fn placed(ann: &mut Player) {
    let crafter = state_of("crafter");
    ann.until(|p| p.client.block_at(2, 63, 0) == crafter).await;
}

#[tokio::test]
async fn a_player_sees_the_switches_and_the_result_and_hears_a_craft() {
    let dir = tempfile::tempdir().unwrap();
    recipes::pack(&dir.path().join("world"));
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 63 0 crafter{Items:[{Slot:0b,id:\"minecraft:oak_log\",count:2}]}");
    placed(&mut ann).await;
    ann.use_on(CRAFTER).await;
    ann.until_shows(&[(RESULT, some("oak_planks", 4))]).await;

    let window = ann.window();
    ann.client.set_slot_state(window, 4, false).await.unwrap();
    // A slot that holds something stays on.
    ann.client.set_slot_state(window, 0, false).await.unwrap();
    ann.until(|p| p.data.get(&4) == Some(&1)).await;
    assert_eq!(ann.data.get(&0), Some(&0));
    drop(ann);
    instance.shutdown().await;

    // The switches are kept.
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let mut bob = joined(&instance, "Bob").await;
    ann.use_on(CRAFTER).await;
    ann.until(|p| p.data.contains_key(&4)).await;
    assert_eq!(ann.data.get(&4), Some(&1));
    instance.command("setblock 3 63 0 redstone_block");
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let both = |got: &[Seen]| got.iter().filter_map(event).count() >= 2;
    let got = until(&mut bob, read, both).await;
    let events: Vec<i32> = got.iter().filter_map(event).collect();
    // It throws the planks, with their sound and smoke.
    assert_eq!(events, [1049, 2010]);
    nothing_for(&mut bob, 500, |s| event(s).is_some()).await;
    ann.until(|p| p.data.get(&POWERED) == Some(&1)).await;
    assert_eq!(ann.screen().at(0), some("oak_log", 1));
    instance.shutdown().await;
}

/// A screen that stayed open through the switch to spectator switches no slot (#1944).
#[tokio::test]
async fn a_spectator_switches_no_slot() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 63 0 crafter");
    placed(&mut ann).await;
    ann.use_on(CRAFTER).await;
    ann.until(|p| p.data.contains_key(&4)).await;
    game_mode(&instance, &mut ann, "Ann", "spectator").await;
    let window = ann.window();
    ann.client.set_slot_state(window, 4, false).await.unwrap();
    // The switch is handled by the time that a use after it is acknowledged.
    ann.use_on([1, 62, 0]).await;
    ann.stays(500, |p| p.data.get(&4) == Some(&0)).await;
    instance.shutdown().await;
}
