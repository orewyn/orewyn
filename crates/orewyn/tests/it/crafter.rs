//! The crafter in a running instance: a player switches its slots, sees what it makes, and
//! hears it craft.

use crate::common;

use common::building::{joined, start, world};
use common::inventory::{Player, some};
use common::worlds::seen;
use orewyn::tools::testclient::Seen;

const CRAFTER: [i32; 3] = [2, 63, 0];
/// The data slot of the signal, after the nine of the slots.
const POWERED: i16 = 9;
/// The slot of the screen that shows what the grid makes.
const RESULT: usize = 45;

#[tokio::test]
async fn a_player_sees_the_switches_and_the_result_and_hears_a_craft() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 63 0 crafter{Items:[{Slot:0b,id:\"minecraft:oak_log\",count:2}]}");
    ann.wait(500).await;
    ann.use_on(CRAFTER).await;
    assert_eq!(ann.screen().at(RESULT), some("oak_planks", 4));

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
    assert_eq!(ann.data.get(&4), Some(&1));
    instance.command("setblock 3 63 0 redstone_block");
    let events: Vec<i32> = seen(&mut bob, 1_000)
        .await
        .into_iter()
        .filter_map(|s| match s {
            Seen::LevelEvent(event, (2, 63, 0), _, _) => Some(event),
            _ => None,
        })
        .collect();
    // It throws the planks, with their sound and smoke.
    assert_eq!(events, [1049, 2010]);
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
    ann.wait(500).await;
    ann.use_on(CRAFTER).await;
    instance.command("gamemode spectator Ann");
    ann.wait(300).await;
    let window = ann.window();
    ann.client.set_slot_state(window, 4, false).await.unwrap();
    ann.wait(500).await;
    assert_eq!(ann.data.get(&4), Some(&0));
    instance.shutdown().await;
}
