//! A plugin stops and saves the instance, turns the saving between ticks off and on, and
//! sets the idle timeout.

use std::path::Path;
use std::time::Duration;

use orewyn::clock::SystemClock;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};
use serde_json::json;

use crate::common;
use crate::common::answers::seen_until;
use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::lists::stops;
use crate::common::management::connect;
use crate::common::plugins;
use crate::common::worlds::{join, stays};
use crate::management::table;
use crate::world_settings::get;

/// Runs a command that answers nothing, and lets the tick that applies it end.
async fn applied(client: &mut TestClient, line: &str) {
    client.command(line).await.unwrap();
    client.seen_in(Duration::from_millis(500)).await.unwrap();
}

/// Runs a command and waits for a message that says `words`.
async fn answered(client: &mut TestClient, line: &str, words: &str) {
    client.command(line).await.unwrap();
    let says = |s: &Seen| matches!(s, Seen::Message(m) if m.contains(words));
    seen_until(client, |got| got.iter().any(says)).await;
}

#[tokio::test]
async fn a_plugin_saves_while_the_saving_between_ticks_is_off_and_stops() {
    let dir = plugins::package_of("orewyn_test_operate");
    let store = tempfile::tempdir().unwrap();
    let world = format!("storage = \"vanilla:anvil\"\npath = {:?}", store.path());
    let extra = format!(
        "gamemode = \"creative\"\n[worlds.\"orewyn:world\"]\n{world}\n{}",
        table("")
    );
    let config = plugins::config(&dir, &extra);
    let instance = Instance::start(&config).await.unwrap();
    let mut management = connect(instance.management_addr().unwrap()).await;
    let (mut ann, _) = join(&instance, "Ann").await;

    answered(&mut ann, "kept", "kept true").await;
    applied(&mut ann, "keep off").await;
    answered(&mut ann, "kept", "kept false").await;
    assert_eq!(get(&mut management, "autosave").await, json!(false));
    let region = Path::new(store.path()).join("dimensions/minecraft/overworld/region/r.0.0.mca");
    // Two save intervals.
    stays(&mut ann, 2000, |_| !region.exists()).await;
    // The answer comes once the files are written.
    answered(&mut ann, "store", "stored true").await;
    assert!(region.exists());
    applied(&mut ann, "keep on").await;
    answered(&mut ann, "kept", "kept true").await;

    answered(&mut ann, "idle 5", "idle set").await;
    assert_eq!(get(&mut management, "player_idle_timeout").await, json!(5));

    ann.command("halt").await.unwrap();
    assert!(stops(&instance).await, "the instance was not asked to stop");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_game_instance_refuses_the_idle_timeout_of_a_plugin() {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_operate");
    let certs = tempfile::tempdir().unwrap();
    orewyn::net::link::certs::create_ca(certs.path(), &SystemClock).unwrap();
    let name = "game-1".parse().unwrap();
    let role = orewyn::net::link::Role::Game;
    orewyn::net::link::certs::issue(certs.path(), &name, role, 1, &SystemClock).unwrap();
    let extra = format!(
        "mode = \"game\"\n[cluster]\nname = \"game-1\"\ncertificates = '{}'\n\
         listen = \"127.0.0.1:0\"\n",
        certs.path().display(),
    );
    let config = plugins::config(&dir, &extra);
    let instance = Instance::start(&config).await.unwrap();
    instance.command("idle 5");
    // Nothing to see on a game instance without a proxy: the log holds the answer.
    let refused = ["idle refused: a game instance has no idle timeout"];
    let until = clock::now() + Duration::from_secs(20);
    while !common::logs::has_line(&refused) {
        assert!(clock::now() < until, "{:#?}", common::logs::lines());
        clock::sleep(Duration::from_millis(50)).await;
    }
    instance.shutdown().await;
}
