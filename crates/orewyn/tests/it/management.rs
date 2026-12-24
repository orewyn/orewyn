//! The management protocol, through its network interface. What a client gets
//! was recorded from the vanilla server 26.4.1.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "tests fail loudly"
)]

use std::net::SocketAddr;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;

use crate::common;
use common::management::{Client, SECRET, connect};

pub(crate) fn table(more: &str) -> String {
    format!("[management]\nenabled = true\nport = 0\ntls = false\nsecret = \"{SECRET}\"\n{more}")
}

pub(crate) async fn start(toml: &str) -> (Instance, SocketAddr) {
    let instance = common::start(toml).await;
    let addr = instance.management_addr().expect("the protocol is on");
    assert!(addr.ip().is_loopback(), "localhost by default");
    (instance, addr)
}

#[tokio::test]
async fn it_is_off_by_default() {
    let instance = common::start("").await;
    assert_eq!(instance.management_addr(), None);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_status_names_the_players_online() {
    let (instance, addr) = start(&format!("online-mode = false\n{}", table(""))).await;
    let mut client = connect(addr).await;
    let version = json!({ "name": "26.4.1", "protocol": orewyn::protocol::PROTOCOL_VERSION });
    let status = client.call("minecraft:server/status").await;
    let empty = json!({ "started": true, "version": version });
    assert_eq!(
        status,
        json!({ "jsonrpc": "2.0", "id": 1, "result": empty })
    );

    let mut player = TestClient::connect(instance.local_addr()).await.unwrap();
    let outcome = player.login("Bo", |_, _| {}).await.unwrap();
    let LoginOutcome::Finished(profile) = outcome else {
        panic!("Bo did not log in");
    };
    player.configure(None).await.unwrap();
    player.join().await.unwrap();
    let players = json!([{ "id": profile.id, "name": "Bo" }]);
    // Bo is online from the next tick on.
    let online = async {
        loop {
            // Without a namespace, as vanilla takes it.
            let result = client.call("server/status").await["result"].clone();
            if !result["players"].is_null() {
                return result;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    let online = tokio::time::timeout(Duration::from_secs(10), online);
    assert_eq!(online.await.unwrap()["players"], players);
    instance.shutdown().await;
}

fn vanilla_schema() -> Value {
    let file = format!(
        "{}/../../data/vanilla/{}/reports/json-rpc-api-schema.json",
        env!("CARGO_MANIFEST_DIR"),
        orewyn::protocol::VERSION_NAME,
    );
    let text = std::fs::read_to_string(&file)
        .unwrap_or_else(|e| panic!("{file}: {e}; run `cargo xtask extract-data`"));
    serde_json::from_str(&text).unwrap()
}

#[tokio::test]
async fn the_schema_of_each_served_method_is_vanillas() {
    let (instance, addr) = start(&table("")).await;
    let mut client = connect(addr).await;
    let ours = client.call("rpc.discover").await["result"].clone();
    let vanilla = vanilla_schema();
    assert_eq!(ours["openrpc"], vanilla["openrpc"]);
    assert_eq!(ours["info"], vanilla["info"]);
    let methods = ours["methods"].as_array().unwrap();
    let lists = ["allowlist", "operators", "bans", "ip_bans"];
    let verbs = ["", "/set", "/add", "/remove", "/clear"];
    let mut served: Vec<String> = lists
        .iter()
        .flat_map(|l| verbs.map(|v| format!("{l}{v}")))
        .chain(["server/status", "players", "players/kick"].map(str::to_owned))
        .chain(["server/save", "server/stop", "server/system_message"].map(str::to_owned))
        .chain(["", "/set"].map(|v| format!("serversettings/status_heartbeat_interval{v}")))
        .chain(
            [
                "motd",
                "max_players",
                "use_allowlist",
                "accept_transfers",
                "view_distance",
                "enforce_allowlist",
                "status_replies",
                "hide_online_players",
                "player_idle_timeout",
                "operator_user_permission_level",
                "pause_when_empty_seconds",
                "spawn_protection_radius",
                "allow_flight",
                "game_mode",
                "force_game_mode",
                "entity_broadcast_range",
                "simulation_distance",
                "autosave",
                "difficulty",
            ]
            .into_iter()
            .flat_map(|s| ["", "/set"].map(|v| format!("serversettings/{s}{v}"))),
        )
        .chain(
            [
                "gamerules",
                "gamerules/update",
                "notification/gamerules/updated",
            ]
            .map(str::to_owned),
        )
        .chain(
            [
                "started", "stopping", "saving", "saved", "activity", "status",
            ]
            .map(|n| format!("notification/server/{n}")),
        )
        .chain(
            ["players/joined", "players/left"]
                .into_iter()
                .chain(["operators/added", "operators/removed", "allowlist/added"])
                .chain(["allowlist/removed", "ip_bans/added", "ip_bans/removed"])
                .chain(["bans/added", "bans/removed"])
                .map(|n| format!("notification/{n}")),
        )
        .map(|n| format!("minecraft:{n}"))
        .collect();
    served.sort();
    let mut names: Vec<&str> = methods.iter().filter_map(|m| m["name"].as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, served);
    for method in methods {
        let theirs = vanilla["methods"].as_array().unwrap();
        assert!(theirs.contains(method), "not as vanilla: {method}");
    }
    for (name, schema) in ours["components"]["schemas"].as_object().unwrap() {
        assert_eq!(schema, &vanilla["components"]["schemas"][name], "{name}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bad_message_gets_vanillas_error_and_the_connection_stays() {
    let (instance, addr) = start(&table("")).await;
    let mut client = connect(addr).await;
    for (sent, id, code, data) in [
        (
            r#"{"method":"nope","id":2}"#,
            json!(2),
            -32601,
            Some("Method not found: nope"),
        ),
        (r#"{"jsonrpc":"2.0","id":3}"#, json!(3), -32600, None),
        ("nonsense", Value::Null, -32600, None),
        (
            r#"{"method":"server/status","params":[1],"id":"a"}"#,
            json!("a"),
            -32602,
            Some("Expected no params, or an empty array"),
        ),
    ] {
        client.send(sent).await;
        let got = client.recv().await;
        assert_eq!(got["id"], id, "{sent}");
        assert_eq!(got["error"]["code"], code, "{sent}");
        assert_eq!(got["error"]["data"].as_str(), data, "{sent}");
    }
    client.send("{").await;
    assert_eq!(client.recv().await["error"]["code"], -32700);
    // A notification gets nothing, so the next answer is the batch's.
    client.send(r#"{"method":"server/status"}"#).await;
    let batch = r#"[{"method":"server/status","id":4},{"method":"nope"}]"#;
    client.send(batch).await;
    let answers = client.recv().await;
    assert_eq!(answers.as_array().unwrap().len(), 1);
    assert_eq!(answers[0]["id"], 4);
    instance.shutdown().await;
}

async fn closed_with(client: &mut Client, code: CloseCode) {
    match client.next().await {
        Some(Message::Close(Some(frame))) => assert_eq!(frame.code, code),
        other => panic!("not closed: {other:?}"),
    }
}

#[tokio::test]
async fn a_batch_of_numbers_and_a_huge_message_close_the_connection() {
    let (instance, addr) = start(&table("")).await;
    let mut client = connect(addr).await;
    client.send("[1]").await;
    closed_with(&mut client, CloseCode::Normal).await;
    let mut client = connect(addr).await;
    client.send(&"x".repeat(70_000)).await;
    closed_with(&mut client, CloseCode::Size).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_that_does_not_read_is_disconnected() {
    let (instance, addr) = start(&table("")).await;
    let mut deaf = connect(addr).await;
    // Each answer echoes the id, so the answers soon fill the socket.
    let request = json!({ "method": "server/status", "id": "x".repeat(60_000) }).to_string();
    let flood = async {
        for _ in 0..2000 {
            if futures_util::SinkExt::send(&mut deaf.0, Message::text(request.clone()))
                .await
                .is_err()
            {
                return;
            }
        }
        panic!("the instance took 120 MB of requests from a client that reads nothing");
    };
    tokio::time::timeout(Duration::from_secs(40), flood)
        .await
        .expect("disconnected");
    // The instance still ticks and answers others.
    let mut other = connect(addr).await;
    assert_eq!(other.call("server/status").await["result"]["started"], true);
    instance.shutdown().await;
}
