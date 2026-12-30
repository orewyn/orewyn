//! The vanilla settings of how the worlds treat their players (`config/play.rs`), as a
//! client of the game sees them.

use crate::common::clock::count_ticks;
use std::net::SocketAddr;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, GameType};
use orewyn::tools::testclient::{KeptAlive, Seen, TestClient};
use serde_json::{Value, json};

use crate::common;
use crate::management::table;
use common::building::{HOTBAR, handled, item, providers, state};
use common::lists::Lists;
use common::management::{Client, connect};
use common::worlds::{join, round_trip};

/// A flat world with vanilla's physics and `keys` above its tables.
pub(crate) async fn started(keys: &str, world: &str) -> (Instance, SocketAddr) {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{keys}\n\
         [worlds]\nview-distance = 6\nsave-interval = 20\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n\
         physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\nspawn = [0.5, 63.0, 0.5]\n{world}\n{}",
        table("")
    );
    let config = Config::from_toml(&text).unwrap();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .unwrap();
    let addr = instance.management_addr().unwrap();
    (instance, addr)
}

/// Joins, and returns the game mode that the client has after the join.
pub(crate) async fn joined(instance: &Instance, name: &str) -> (TestClient, u8) {
    let (mut client, joined) = join(instance, name).await;
    let mut mode = match joined.game_type {
        GameType::Survival => 0,
        GameType::Creative => CREATIVE,
        GameType::Adventure => ADVENTURE,
        GameType::Spectator => 3,
    };
    // The instance tells a mode that it changes at the join before it answers.
    for event in round_trip(&mut client, name).await {
        if let Seen::GameMode(now) = event {
            mode = now;
        }
    }
    let wait = Duration::from_secs(30);
    assert!(client.wait_for_chunks(25, wait).await.unwrap());
    (client, mode)
}

pub(crate) const CREATIVE: u8 = 1;
const ADVENTURE: u8 = 2;

pub(crate) async fn get(client: &mut Client, setting: &str) -> Value {
    client.call(&format!("serversettings/{setting}")).await["result"].clone()
}

pub(crate) async fn set(client: &mut Client, setting: &str, param: Value) {
    let method = format!("serversettings/{setting}/set");
    let answer = client.call_with(&method, param.clone()).await;
    assert_eq!(answer["result"], param, "{method}: {answer}");
    assert_eq!(get(client, setting).await, param, "{setting}");
}

#[tokio::test]
async fn every_setting_has_vanillas_default_and_is_set_and_checked() {
    let (instance, addr) = started("", "").await;
    let mut management = connect(addr).await;
    for (setting, default, other) in [
        ("pause_when_empty_seconds", json!(60), json!(0)),
        ("spawn_protection_radius", json!(16), json!(3)),
        ("allow_flight", json!(false), json!(true)),
        ("game_mode", json!("survival"), json!("creative")),
        ("force_game_mode", json!(false), json!(true)),
        ("entity_broadcast_range", json!(100), json!(50)),
        ("simulation_distance", json!(10), json!(4)),
        ("autosave", json!(true), json!(false)),
        ("difficulty", json!("easy"), json!("hard")),
    ] {
        assert_eq!(get(&mut management, setting).await, default, "{setting}");
        set(&mut management, setting, other).await;
    }
    for (setting, bad) in [
        ("game_mode", json!("hardcore")),
        ("difficulty", json!("brutal")),
        ("entity_broadcast_range", json!(9)),
        ("simulation_distance", json!(33)),
    ] {
        let method = format!("serversettings/{setting}/set");
        let answer = management.call_with(&method, bad).await;
        assert_eq!(answer["error"]["code"], -32602, "{method}: {answer}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_new_player_gets_the_game_mode_and_a_forced_one_at_every_join() {
    let lists = Lists::new("world-settings-mode");
    let store = lists.path("world");
    let world = format!("storage = \"vanilla:anvil\"\npath = {store:?}");
    let keys = format!("gamemode = \"creative\"\n{}", lists.toml());
    let (instance, addr) = started(&keys, &world).await;
    let mut management = connect(addr).await;
    let (ann, mode) = joined(&instance, "Ann").await;
    assert_eq!(mode, CREATIVE);
    drop(ann);
    set(&mut management, "game_mode", json!("adventure")).await;
    // Ann keeps the mode that was saved; Bob is new.
    let (ann, mode) = joined(&instance, "Ann").await;
    assert_eq!(mode, CREATIVE);
    let (_bob, mode) = joined(&instance, "Bob").await;
    assert_eq!(mode, ADVENTURE);
    drop(ann);
    set(&mut management, "force_game_mode", json!(true)).await;
    let (_ann, mode) = joined(&instance, "Ann").await;
    assert_eq!(mode, ADVENTURE);
    instance.shutdown().await;
}

/// The stone beside the spawn point that a creative player breaks and sets again.
pub(crate) async fn places(client: &mut TestClient, x: i32, sequence: i32) -> bool {
    client
        .set_creative_slot(HOTBAR, item("glass"))
        .await
        .unwrap();
    client
        .use_item_on([x, 62, 0], BlockFace::Up, sequence)
        .await
        .unwrap();
    handled(client).await;
    client.block_at(x, 63, 0) == state("glass")
}

#[tokio::test]
async fn only_operators_build_near_the_spawn() {
    let lists = Lists::new("world-settings-protection");
    let keys = format!(
        "gamemode = \"creative\"\nspawn-protection = 2\n{}",
        lists.toml()
    );
    let (instance, addr) = started(&keys, "").await;
    let mut management = connect(addr).await;
    let (mut ann, _) = joined(&instance, "Ann").await;
    let (mut bob, _) = joined(&instance, "Bob").await;
    assert!(!places(&mut bob, 2, 1).await, "inside the radius");
    assert!(places(&mut bob, 3, 2).await, "outside it");
    assert!(places(&mut ann, 1, 1).await, "an operator");
    set(&mut management, "spawn_protection_radius", json!(0)).await;
    assert!(places(&mut bob, 2, 3).await, "turned off");
    instance.shutdown().await;
}

/// Hangs the client ten blocks up and returns why it was sent away, if it was.
async fn hovers(client: &mut TestClient) -> Option<String> {
    client.move_in_air(0.5, 73.0, 0.5).await.unwrap();
    match client
        .keep_alive_for(Duration::from_secs(7), true)
        .await
        .unwrap()
    {
        KeptAlive::Disconnected(why) => Some(why),
        KeptAlive::Open(_) => None,
    }
}

#[tokio::test]
async fn a_floating_player_is_kicked_unless_flight_is_allowed() {
    let (instance, addr) = started("", "").await;
    let mut management = connect(addr).await;
    let (mut ann, _) = joined(&instance, "Ann").await;
    assert_eq!(
        hovers(&mut ann).await.as_deref(),
        Some("multiplayer.disconnect.flying")
    );
    set(&mut management, "allow_flight", json!(true)).await;
    let (mut bob, _) = joined(&instance, "Bob").await;
    assert_eq!(hovers(&mut bob).await, None);
    instance.shutdown().await;
}
