//! Game rules and settings that change over the management protocol while the
//! instance runs, as a client of the game sees them.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::net::SocketAddr;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::protocol::generated::types::Intent;
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use serde_json::{Value, json};

use crate::common;
use crate::management::state::until;
use crate::management::{start, table};
use common::management::{Client, connect};

const WORLD: &str = "online-mode = false\n[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\n";

async fn result(client: &mut Client, method: &str, param: Value) -> Value {
    let answer = client.call_with(method, param).await;
    assert!(answer["error"].is_null(), "{method}: {answer}");
    answer["result"].clone()
}

/// The `data` of the error that a call gets.
async fn refused(client: &mut Client, method: &str, param: Value) -> String {
    let answer = client.call_with(method, param).await;
    assert_eq!(answer["error"]["code"], -32602, "{method}: {answer}");
    answer["error"]["data"].as_str().unwrap().to_owned()
}

fn rule(rules: &Value, key: &str) -> Value {
    let all = rules.as_array().unwrap();
    all.iter().find(|r| r["key"] == key).unwrap().clone()
}

async fn server_list(addr: SocketAddr) -> Value {
    let mut client = TestClient::connect(addr).await.unwrap();
    client.status().await.unwrap()
}

async fn login(addr: SocketAddr, intent: Intent) -> LoginOutcome {
    let mut client = TestClient::connect(addr).await.unwrap();
    client.handshake(intent).await.unwrap();
    client
        .login_after_handshake("Steve", |_, _| {})
        .await
        .unwrap()
}

#[tokio::test]
async fn a_game_rule_is_listed_changed_and_told() {
    let (instance, addr) = start(&table("")).await;
    let mut client = connect(addr).await;
    let all = client.call("minecraft:gamerules").await["result"].clone();
    let speed = "minecraft:random_tick_speed";
    let inventory = "minecraft:keep_inventory";
    assert_eq!(
        rule(&all, inventory),
        json!({ "key": inventory, "type": "boolean", "value": false })
    );
    // A whole number may come as a string.
    let param = json!({ "key": speed, "value": "7" });
    let changed = result(&mut client, "gamerules/update", param).await;
    let typed = json!({ "key": speed, "type": "integer", "value": 7 });
    assert_eq!(changed, typed);
    assert_eq!(until(&mut client, "gamerules/updated").await, typed);
    let all = client.call("minecraft:gamerules").await["result"].clone();
    assert_eq!(rule(&all, speed), typed);
    // A command tells of its change too.
    instance.command("gamerule keep_inventory true");
    assert_eq!(
        until(&mut client, "gamerules/updated").await,
        json!({ "key": inventory, "type": "boolean", "value": true })
    );
    for (param, says) in [
        (json!({ "key": inventory, "value": 1 }), "takes a boolean"),
        (json!({ "key": speed, "value": true }), "takes a integer"),
        (json!({ "key": speed, "value": -1 }), "it is 0 to"),
        (
            json!({ "key": "minecraft:nope", "value": 1 }),
            "Unknown game rule",
        ),
    ] {
        let data = refused(&mut client, "gamerules/update", param).await;
        assert!(data.contains(says), "{data}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn the_server_list_and_logins_follow_the_settings() {
    let (instance, addr) = start(&format!("online-mode = false\n{}", table(""))).await;
    let game = instance.local_addr();
    let mut client = connect(addr).await;
    let motd = result(&mut client, "serversettings/motd/set", json!("Changed")).await;
    assert_eq!(motd, json!("Changed"));
    let max = result(&mut client, "serversettings/max_players/set", json!(7)).await;
    assert_eq!(max, json!(7));
    let status = server_list(game).await;
    assert_eq!(
        status["description"],
        json!({ "text": "Changed" }),
        "{status}"
    );
    assert_eq!(status["players"]["max"], 7);

    let finished = |o| matches!(o, LoginOutcome::Finished(_));
    assert!(!finished(login(game, Intent::Transfer).await));
    let method = "serversettings/accept_transfers/set";
    assert_eq!(result(&mut client, method, json!(true)).await, json!(true));
    assert!(finished(login(game, Intent::Transfer).await));

    let method = "serversettings/use_allowlist/set";
    assert_eq!(result(&mut client, method, json!(true)).await, json!(true));
    assert!(!finished(login(game, Intent::Login).await));
    // A command and the protocol change the same setting.
    instance.command("whitelist off");
    let used = async {
        while client.call("serversettings/use_allowlist").await["result"] != json!(false) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), used)
        .await
        .unwrap();
    assert!(finished(login(game, Intent::Login).await));

    let data = refused(&mut client, "serversettings/view_distance/set", json!(64)).await;
    assert_eq!(data, "view_distance is 2 to 32, not 64");
    instance.shutdown().await;
}

async fn flat_world() -> (Instance, SocketAddr) {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {data:?}\n{WORLD}{}",
        table("")
    );
    let config = Config::from_toml(&text).unwrap();
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    let addr = instance.management_addr().unwrap();
    (instance, addr)
}

#[tokio::test]
async fn a_player_gets_the_new_view_distance() {
    let (instance, addr) = flat_world().await;
    let mut player = TestClient::connect(instance.local_addr()).await.unwrap();
    player.login("Steve", |_, _| {}).await.unwrap();
    player.configure(None).await.unwrap();
    player.join().await.unwrap();
    let wait = Duration::from_secs(20);
    assert!(player.wait_for_chunks(25, wait).await.unwrap());
    let mut client = connect(addr).await;
    for (distance, side) in [(4, 9), (2, 5)] {
        let method = "serversettings/view_distance/set";
        let set = result(&mut client, method, json!(distance)).await;
        assert_eq!(set, json!(distance));
        let there = async {
            while player.view_radius() != Some(distance)
                || player.chunk_positions().len() != side * side
            {
                player.seen_for(Duration::from_millis(100)).await.unwrap();
            }
        };
        let got = tokio::time::timeout(wait, there).await;
        assert!(
            got.is_ok(),
            "{distance}: {}",
            player.chunk_positions().len()
        );
    }
    instance.shutdown().await;
}
