//! The vanilla settings of what ticks, what is shown and what is saved
//! (`config/play.rs`), as a client of the game sees them.

use crate::common::clock;
use std::path::Path;
use std::time::Duration;

use orewyn::tools::testclient::Fought;
use orewyn::tools::testclient::protocol::generated::types::Difficulty;
use serde_json::json;

use crate::common;
use crate::world_settings::{joined, places, set, started};
use common::holds::until_holds;
use common::lists::Lists;
use common::management::connect;
use common::worlds::{fought_until, round_trip, seen, seen_for_ticks};

#[tokio::test]
async fn the_worlds_stand_still_while_nobody_is_online() {
    let (instance, _) = started("pause-when-empty-seconds = 1", "").await;
    let time = async |name: &str| {
        let (mut client, _) = joined(&instance, name).await;
        seen(&mut client, 1200).await;
        client.time().unwrap().0
    };
    let first = time("Ann").await;
    // Four seconds empty: one runs, three stand still.
    clock::sleep(Duration::from_secs(4)).await;
    let second = time("Bob").await;
    let passed = second - first;
    assert!(passed < 100, "{first} {second}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_clients_hear_of_the_difficulty_and_the_simulation_distance() {
    let (instance, addr) = started("", "").await;
    let mut management = connect(addr).await;
    let (mut ann, _) = joined(&instance, "Ann").await;
    set(&mut management, "difficulty", json!("hard")).await;
    let hard = Fought::Difficulty(Difficulty::Hard);
    let told = fought_until(&mut ann, |got| got.contains(&hard)).await;
    assert!(told.contains(&hard), "{told:?}");
    set(&mut management, "simulation_distance", json!(4)).await;
    until_holds(&mut ann, |c| c.simulation_distance() == Some(4)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_smaller_broadcast_range_shows_players_less_far() {
    let (instance, addr) = started("gamemode = \"creative\"", "").await;
    let mut management = connect(addr).await;
    let (mut ann, _) = joined(&instance, "Ann").await;
    let (mut bob, _) = joined(&instance, "Bob").await;
    let mut x = 0.5;
    while x < 60.0 {
        x += 8.0;
        bob.move_to(x, 63.0, 0.5).await.unwrap();
        clock::sleep(Duration::from_millis(60)).await;
    }
    // Until the instance has Bob where he went, and has told Ann of it.
    round_trip(&mut bob, "Bob").await;
    seen_for_ticks(&instance, &mut ann, 16).await;
    assert_eq!(ann.entities().count(), 1, "vanilla's range");
    // 32 chunks at 10 percent are 51 blocks.
    set(&mut management, "entity_broadcast_range", json!(10)).await;
    until_holds(&mut ann, |c| c.entities().count() == 0).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn nothing_is_saved_between_ticks_while_autosave_is_off() {
    let lists = Lists::new("world-settings-autosave");
    let store = lists.path("world");
    let world = format!("storage = \"vanilla:anvil\"\npath = {store:?}");
    let keys = format!(
        "gamemode = \"creative\"\nspawn-protection = 0\n{}",
        lists.toml()
    );
    let (instance, addr) = started(&keys, &world).await;
    let mut management = connect(addr).await;
    set(&mut management, "autosave", json!(false)).await;
    let (mut ann, _) = joined(&instance, "Ann").await;
    assert!(places(&mut ann, 3, 1).await);
    // Two save intervals.
    clock::ticks_pass(&instance, 40).await;
    let region = Path::new(&store).join("dimensions/minecraft/overworld/region/r.0.0.mca");
    assert!(!region.exists(), "saved while autosave was off");
    set(&mut management, "autosave", json!(true)).await;
    let saved = async {
        while !region.exists() {
            clock::sleep(Duration::from_millis(100)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), saved)
        .await
        .unwrap();
    instance.shutdown().await;
}
