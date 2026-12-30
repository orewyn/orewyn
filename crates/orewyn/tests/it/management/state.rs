//! Saving, stopping, system messages and the life of an instance over the
//! management protocol.

use crate::common::clock;
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;

use crate::common;
use crate::management::{start, table};
use common::answers::seen_until;
use common::management::{Client, connect};
use common::worlds::{join, nothing_for, seen};

pub(crate) async fn result(client: &mut Client, method: &str, param: Value) -> Value {
    let answer = client.call_with(method, param).await;
    assert!(answer["error"].is_null(), "{method}: {answer}");
    answer["result"].clone()
}

/// Reads until the notification `kind`, and returns its value.
pub(crate) async fn until(client: &mut Client, kind: &str) -> Value {
    loop {
        let (got, value) = client.notification().await;
        if got == kind {
            return value;
        }
    }
}

/// An instance with a world that is saved in `dir`.
async fn saved_world(dir: &Path, save_interval: u32) -> (Instance, SocketAddr) {
    start(&format!(
        "online-mode = false\n{}[worlds]\nview-distance = 2\nsave-interval = {save_interval}\n\
         [worlds.\"orewyn:world\"]\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
        table(""),
        dir.display().to_string()
    ))
    .await
}

fn has_file_of(dir: &Path, name: &str) -> bool {
    std::fs::read_dir(dir).unwrap().any(|entry| {
        let path = entry.unwrap().path();
        if path.is_dir() {
            has_file_of(&path, name)
        } else {
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(name)
        }
    })
}

#[tokio::test]
async fn save_writes_the_players_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, addr) = saved_world(dir.path(), 100_000).await;
    let (ann, joined) = join(&instance, "Ann").await;
    let mut client = connect(addr).await;
    let file = orewyn::tools::testclient::auth::offline_uuid("Ann").to_string();
    assert!(!has_file_of(dir.path(), &file), "{joined:?}");
    // The answer comes first, then what happened on the way.
    let saved = result(&mut client, "server/save", json!(true)).await;
    assert_eq!(saved, json!(true));
    assert!(has_file_of(dir.path(), &file));
    until(&mut client, "server/saving").await;
    until(&mut client, "server/saved").await;
    drop(ann);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_periodic_save_is_told() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, addr) = saved_world(dir.path(), 10).await;
    let mut client = connect(addr).await;
    until(&mut client, "server/saving").await;
    until(&mut client, "server/saved").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn stop_asks_for_a_stop_and_stopping_comes_before_the_close() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, addr) = saved_world(dir.path(), 100_000).await;
    let mut client = connect(addr).await;
    assert_eq!(client.call("server/stop").await["result"], true);
    let stats = instance.kernel_stats();
    tokio::time::timeout(Duration::from_secs(10), stats.stop_requested())
        .await
        .expect("a stop was asked for");
    // As the binary does.
    instance.shutdown().await;
    let mut told = Vec::new();
    while let Some(Message::Text(text)) = client.next().await {
        let message: Value = serde_json::from_str(&text).unwrap();
        told.push(message["method"].as_str().unwrap().to_owned());
    }
    let expected = ["server/stopping", "server/saving", "server/saved"]
        .map(|n| format!("minecraft:notification/{n}"));
    assert_eq!(told, expected);
}

#[tokio::test]
async fn system_messages_reach_all_players_or_those_named() {
    let (instance, addr) = start(&format!("online-mode = false\n{}", table(""))).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bo, _) = join(&instance, "Bo").await;
    seen(&mut ann, 300).await;
    seen(&mut bo, 100).await;
    let mut client = connect(addr).await;
    let send = |message: Value| json!({ "message": message, "overlay": false });

    let all = send(json!({ "literal": "Restart soon" }));
    assert_eq!(
        result(&mut client, "server/system_message", all).await,
        true
    );
    let hello = Seen::Message("Restart soon".to_owned());
    for client in [&mut ann, &mut bo] {
        let got = seen_until(client, |got| got.contains(&hello)).await;
        assert_eq!(got, std::slice::from_ref(&hello));
    }
    nothing_for(&mut ann, 300, |_| true).await;
    nothing_for(&mut bo, 100, |_| true).await;

    let one = json!({ "message": { "translatable": "multiplayer.player.joined",
        "translatableParams": ["Bo"] }, "overlay": true,
        "receivingPlayers": [{ "name": "Bo" }, { "name": "Nobody" }] });
    assert_eq!(
        result(&mut client, "server/system_message", one).await,
        true
    );
    let translated = Seen::ActionBar("multiplayer.player.joined(Bo)".to_owned());
    let got = seen_until(&mut bo, |got| got.contains(&translated)).await;
    assert_eq!(got, [translated]);
    nothing_for(&mut bo, 300, |_| true).await;
    nothing_for(&mut ann, 100, |_| true).await;

    // As vanilla: nothing without a text, or to an empty list.
    let empty = json!({ "message": { "literal": "x" }, "overlay": false,
        "receivingPlayers": [] });
    for nothing in [send(json!({})), empty] {
        let answer = result(&mut client, "server/system_message", nothing).await;
        assert_eq!(answer, false);
    }
    nothing_for(&mut ann, 300, |_| true).await;
    let long = send(json!({ "literal": "x".repeat(40_000) }));
    let refused = client.call_with("server/system_message", long).await;
    assert_eq!(refused["error"]["code"], -32602);
    instance.shutdown().await;
}

const INTERVAL: &str = "serversettings/status_heartbeat_interval";

#[tokio::test]
async fn the_heartbeat_comes_at_the_interval_and_never_at_zero() {
    let (instance, addr) = start(&table("")).await;
    let mut client = connect(addr).await;
    assert_eq!(client.call(INTERVAL).await["result"], 0);
    let silent = tokio::time::timeout(Duration::from_millis(1500), client.next()).await;
    assert!(silent.is_err(), "{silent:?}");
    let set = format!("{INTERVAL}/set");
    assert_eq!(result(&mut client, &set, json!(1)).await, 1);
    let status = until(&mut client, "server/status").await;
    assert_eq!(status["started"], true);
    let since = clock::now();
    until(&mut client, "server/status").await;
    assert!(clock::since(since) >= Duration::from_millis(800));
    assert_eq!(result(&mut client, &set, json!(0)).await, 0);
    // One may have been on its way.
    let _ = tokio::time::timeout(Duration::from_millis(200), client.next()).await;
    let silent = tokio::time::timeout(Duration::from_millis(1500), client.next()).await;
    assert!(silent.is_err(), "{silent:?}");
    let huge = client.call_with(&set, json!(1_u64 << 40)).await;
    assert_eq!(huge["error"]["code"], -32602);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_config_sets_the_first_interval() {
    let (instance, addr) = start(&table("status-heartbeat-interval = 7\n")).await;
    let mut client = connect(addr).await;
    assert_eq!(client.call(INTERVAL).await["result"], 7);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_login_is_activity() {
    let (instance, addr) = start(&format!("online-mode = false\n{}", table(""))).await;
    let mut client = connect(addr).await;
    let mut ann = TestClient::connect(instance.local_addr()).await.unwrap();
    ann.login("Ann", |_, _| {}).await.unwrap();
    let activity = json!({ "jsonrpc": "2.0", "method": "minecraft:notification/server/activity" });
    assert_eq!(client.recv().await, activity);
    instance.shutdown().await;
}
