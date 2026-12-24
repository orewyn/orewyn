//! Players and the access lists over the management protocol.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::net::SocketAddr;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Seen, TestClient};
use serde_json::{Value, json};

use crate::common;
use crate::management::{start, table};
use common::lists::{Lists, may, offline, refused};
use common::management::{Client, connect};
use common::worlds::{join, seen};

async fn started(lists: &Lists) -> (Instance, SocketAddr) {
    start(&offline(lists, &table(""))).await
}

fn player(name: &str) -> Value {
    json!({ "id": offline_uuid(name).to_string(), "name": name })
}

async fn result(client: &mut Client, method: &str, param: Value) -> Value {
    let answer = client.call_with(method, param).await;
    assert!(answer["error"].is_null(), "{method}: {answer}");
    answer["result"].clone()
}

async fn get(client: &mut Client, method: &str) -> Value {
    client.call(method).await["result"].clone()
}

async fn refused_param(client: &mut Client, method: &str, param: Value) -> String {
    let error = client.call_with(method, param).await["error"].clone();
    assert_eq!(error["code"], -32602, "{method}: {error}");
    error["data"].as_str().unwrap_or_default().to_owned()
}

#[tokio::test]
async fn operators_and_the_allowlist_are_changed_and_saved() {
    let lists = Lists::new("manage-ops");
    let (instance, addr) = started(&lists).await;
    let mut client = connect(addr).await;
    let op = |name: &str, level: u8, bypass: bool| json!({ "player": player(name), "permissionLevel": level, "bypassesPlayerLimit": bypass });
    let ann = op("Ann", 4, false);
    assert_eq!(get(&mut client, "operators").await, json!([ann]));

    let bob = json!([{ "player": { "name": "Bob" }, "permissionLevel": 2,
        "bypassesPlayerLimit": true }]);
    let ops = result(&mut client, "operators/add", bob).await;
    assert_eq!(ops, json!([ann, op("Bob", 2, true)]));
    assert!(lists.read("ops.json").contains("Bob"));
    // Without a level, that of `op`; without the flag, the one Bob had.
    let again = json!([{ "player": { "name": "Bob" } }]);
    let ops = result(&mut client, "operators/add", again).await;
    assert_eq!(ops, json!([ann, op("Bob", 4, true)]));
    let high = json!([{ "player": { "name": "Cat" }, "permissionLevel": 5 }]);
    let why = refused_param(&mut client, "operators/add", high).await;
    assert!(why.contains("0 to 4"), "{why}");
    let remove = json!([{ "id": offline_uuid("Bob").to_string() }]);
    let ops = result(&mut client, "operators/remove", remove).await;
    assert_eq!(ops, json!([ann]));
    assert_eq!(get(&mut client, "operators/clear").await, json!([]));
    assert_eq!(lists.read("ops.json").trim(), "[]");

    let set = json!([{ "name": "Dan" }, { "name": "Cat" }]);
    let listed = result(&mut client, "allowlist/set", set).await;
    assert_eq!(listed, json!([player("Cat"), player("Dan")]));
    let listed = result(&mut client, "allowlist/remove", json!([{ "name": "cat" }])).await;
    assert_eq!(listed, json!([player("Dan")]));
    let more = json!([player("Eve")]);
    let listed = result(&mut client, "allowlist/add", more).await;
    assert_eq!(listed, json!([player("Dan"), player("Eve")]));
    assert!(lists.read("whitelist.json").contains("Eve"));
    assert_eq!(get(&mut client, "allowlist/clear").await, json!([]));
    instance.shutdown().await;
}

#[tokio::test]
async fn bans_keep_their_reason_source_and_end() {
    let lists = Lists::new("manage-bans");
    let (instance, addr) = started(&lists).await;
    let mut client = connect(addr).await;
    let eve = json!({ "player": player("Eve"), "reason": "grief", "source": "panel",
        "expires": "2999-01-01T00:00:00Z" });
    let gone = json!({ "player": player("Cat"), "expires": "2000-01-01T00:00:00Z" });
    let bans = result(&mut client, "bans/add", json!([eve, gone])).await;
    assert_eq!(bans, json!([eve]), "a ban that ended is not listed");
    let file = lists.read("banned-players.json");
    assert!(file.contains("2999-01-01 00:00:00 +0000"), "{file}");
    assert!(refused(&instance, "Eve").await.unwrap().contains("grief"));
    assert!(refused(&instance, "Cat").await.is_none());

    let plain = json!([{ "player": { "name": "Bob" } }]);
    let bans = result(&mut client, "bans/set", plain).await;
    let bob = json!({ "player": player("Bob"), "reason": "Banned by an operator.",
        "source": "Management server" });
    assert_eq!(bans, json!([bob]));
    let soon = json!([{ "player": { "name": "Bob" }, "expires": "soon" }]);
    refused_param(&mut client, "bans/add", soon).await;
    let bans = result(&mut client, "bans/remove", json!([{ "name": "Bob" }])).await;
    assert_eq!(bans, json!([]));

    let add = json!([{ "ip": "203.0.113.9", "reason": "bots" }, { "ip": "nonsense" }]);
    let ips = result(&mut client, "ip_bans/add", add).await;
    let bots = json!({ "ip": "203.0.113.9", "reason": "bots", "source": "Management server" });
    assert_eq!(ips, json!([bots]));
    let ips = result(&mut client, "ip_bans/remove", json!(["203.0.113.9"])).await;
    assert_eq!(ips, json!([]));
    let ips = result(&mut client, "ip_bans/set", json!([bots])).await;
    assert_eq!(ips, json!([bots]));
    assert_eq!(get(&mut client, "ip_bans/clear").await, json!([]));
    instance.shutdown().await;
}

/// A client that only listens, known to be served.
async fn watcher(addr: SocketAddr) -> Client {
    let mut watcher = connect(addr).await;
    watcher.call("server/status").await;
    watcher
}

#[tokio::test]
async fn a_change_is_told_whoever_made_it() {
    let lists = Lists::new("manage-told");
    let (instance, addr) = started(&lists).await;
    let mut watcher = watcher(addr).await;
    let mut client = connect(addr).await;
    let add = json!([{ "name": "Cat" }]);
    result(&mut client, "allowlist/add", add.clone()).await;
    let told = ("allowlist/added".to_owned(), player("Cat"));
    assert_eq!(watcher.notification().await, told);
    // The same again changes nothing, so the next notice is the next change.
    result(&mut client, "allowlist/add", add).await;
    instance.command("whitelist remove Cat");
    let told = ("allowlist/removed".to_owned(), player("Cat"));
    assert_eq!(watcher.notification().await, told);

    instance.command("op Bob");
    let (kind, operator) = watcher.notification().await;
    assert_eq!(
        (kind.as_str(), &operator["player"]),
        ("operators/added", &player("Bob"))
    );
    assert_eq!(operator["permissionLevel"], 4);
    instance.command("deop Bob");
    assert_eq!(watcher.notification().await.0, "operators/removed");

    instance.command("ban Eve grief");
    let (kind, ban) = watcher.notification().await;
    assert_eq!(
        (kind.as_str(), &ban["reason"]),
        ("bans/added", &json!("grief"))
    );
    instance.command("pardon Eve");
    let told = ("bans/removed".to_owned(), player("Eve"));
    assert_eq!(watcher.notification().await, told);

    instance.command("ban-ip 203.0.113.9");
    let (kind, ban) = watcher.notification().await;
    assert_eq!(
        (kind.as_str(), &ban["ip"]),
        ("ip_bans/added", &json!("203.0.113.9"))
    );
    instance.command("pardon-ip 203.0.113.9");
    let told = ("ip_bans/removed".to_owned(), json!("203.0.113.9"));
    assert_eq!(watcher.notification().await, told);
    instance.shutdown().await;
}

/// The reason of the disconnect that the client gets.
async fn dropped(client: &mut TestClient) -> String {
    while let Ok(Some(s)) = client.next_seen(Duration::from_secs(10)).await {
        if let Seen::Disconnected(reason) = s {
            return reason;
        }
    }
    panic!("not disconnected");
}

#[tokio::test]
async fn players_are_listed_kicked_and_banned() {
    let lists = Lists::new("manage-players");
    let (instance, addr) = started(&lists).await;
    let mut watcher = watcher(addr).await;
    let mut client = connect(addr).await;
    let joined = ("players/joined".to_owned(), player("Bo"));
    let left = ("players/left".to_owned(), player("Bo"));

    let (mut bo, _) = join(&instance, "Bo").await;
    assert_eq!(watcher.notification().await, joined);
    assert_eq!(get(&mut client, "players").await, json!([player("Bo")]));
    let kick = json!([{ "player": { "name": "bo" }, "message": { "literal": "bye now" } },
        { "player": { "name": "Nobody" } }]);
    let kicked = result(&mut client, "players/kick", kick).await;
    assert_eq!(kicked, json!([{ "name": "bo" }]));
    assert_eq!(dropped(&mut bo).await, "bye now");
    assert_eq!(watcher.notification().await, left);

    let (mut bo, _) = join(&instance, "Bo").await;
    assert_eq!(watcher.notification().await, joined);
    let kick = json!([{ "player": player("Bo") }]);
    result(&mut client, "players/kick", kick).await;
    assert_eq!(dropped(&mut bo).await, "multiplayer.disconnect.kicked");
    assert_eq!(watcher.notification().await, left);

    let (mut bo, _) = join(&instance, "Bo").await;
    seen(&mut bo, 400).await;
    assert!(!may(&bo, "stop"));
    result(
        &mut client,
        "operators/add",
        json!([{ "player": player("Bo") }]),
    )
    .await;
    seen(&mut bo, 800).await;
    assert!(may(&bo, "stop"), "the client learns its new level");
    result(&mut client, "bans/add", json!([{ "player": player("Bo") }])).await;
    assert_eq!(dropped(&mut bo).await, "multiplayer.disconnect.banned");

    let (mut cat, _) = join(&instance, "Cat").await;
    let add = json!([{ "player": { "name": "Cat" } }]);
    let ips = result(&mut client, "ip_bans/add", add).await;
    assert_eq!(ips[0]["ip"], "127.0.0.1");
    assert_eq!(dropped(&mut cat).await, "multiplayer.disconnect.ip_banned");
    instance.shutdown().await;
}
