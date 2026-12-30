//! The vanilla settings of who stays connected and what the server list shows
//! (`config/sessions.rs`), as a client of the game sees them.

use crate::common::clock;
use std::net::SocketAddr;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{KeptAlive, Seen, TestClient};
use serde_json::{Value, json};

use crate::common;
use crate::management::state::result;
use crate::management::{start, table};
use common::lists::{Lists, offline};
use common::management::{Client, connect};
use common::worlds::{join, nothing_for, round_trip, seen_until};

async fn started(lists: &Lists, keys: &str) -> (Instance, SocketAddr) {
    start(&offline(lists, &format!("{keys}\n{}", table("")))).await
}

async fn set(client: &mut Client, setting: &str, param: Value) {
    let method = format!("serversettings/{setting}/set");
    assert_eq!(result(client, &method, param.clone()).await, param);
    let get = client.call(&format!("serversettings/{setting}")).await;
    assert_eq!(get["result"], param, "{setting}");
}

async fn status(instance: &Instance) -> Option<Value> {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.status().await.ok()
}

fn names(status: &Value) -> Vec<&str> {
    let sample = status["players"]["sample"].as_array().unwrap();
    sample.iter().map(|e| e["name"].as_str().unwrap()).collect()
}

/// Waits until the client is told that it is not on the whitelist.
async fn sent_away(client: &mut TestClient) {
    let why = "multiplayer.disconnect.not_whitelisted";
    let gone = Seen::Disconnected(why.to_owned());
    let got = seen_until(client, |_, got| got.contains(&gone)).await;
    assert!(got.contains(&gone), "{got:?}");
}

/// The player `name` is still there after what the settings so far do to it.
async fn kept(client: &mut TestClient, name: &str) {
    let got = round_trip(client, name).await;
    let gone = |s: &Seen| matches!(s, Seen::Disconnected(_));
    assert!(!got.iter().any(gone), "{got:?}");
    nothing_for(client, 500, gone).await;
}

#[tokio::test]
async fn the_server_list_names_players_hides_them_or_stays_silent() {
    let lists = Lists::new("session-status");
    let (instance, addr) = started(&lists, "").await;
    let mut management = connect(addr).await;
    let _ann = join(&instance, "Ann").await;
    let listed = status(&instance).await.unwrap();
    assert_eq!(names(&listed), ["Ann"]);
    assert_eq!(
        listed["players"]["sample"][0]["id"],
        offline_uuid("Ann").to_string()
    );

    set(&mut management, "hide_online_players", json!(true)).await;
    let hidden = status(&instance).await.unwrap();
    assert_eq!(names(&hidden), Vec::<&str>::new());
    assert_eq!(hidden["players"]["online"], 1);

    set(&mut management, "status_replies", json!(false)).await;
    assert_eq!(status(&instance).await, None);
    // Players still join.
    let _bob = join(&instance, "Bob").await;
    set(&mut management, "status_replies", json!(true)).await;
    assert!(status(&instance).await.is_some());
    instance.shutdown().await;
}

#[tokio::test]
async fn the_config_keys_hold_from_the_start() {
    let lists = Lists::new("session-keys");
    let keys = "hide-online-players = true\nop-permission-level = 2\nenforce-whitelist = true\n\
                player-idle-timeout = 30";
    let (instance, addr) = started(&lists, keys).await;
    let mut management = connect(addr).await;
    for (setting, value) in [
        ("hide_online_players", json!(true)),
        ("status_replies", json!(true)),
        ("operator_user_permission_level", json!(2)),
        ("enforce_allowlist", json!(true)),
        ("player_idle_timeout", json!(30)),
    ] {
        let get = management.call(&format!("serversettings/{setting}")).await;
        assert_eq!(get["result"], value, "{setting}");
    }
    let _ann = join(&instance, "Ann").await;
    assert_eq!(names(&status(&instance).await.unwrap()), Vec::<&str>::new());
    instance.shutdown().await;

    let (silent, _) = started(&lists, "enable-status = false").await;
    assert_eq!(status(&silent).await, None);
    silent.shutdown().await;
}

#[tokio::test]
async fn an_enforced_whitelist_sends_unlisted_players_away_at_once() {
    let lists = Lists::new("session-enforce");
    let listed = json!([
        { "uuid": offline_uuid("Bob").to_string(), "name": "Bob" },
        { "uuid": offline_uuid("Dan").to_string(), "name": "Dan" },
    ]);
    lists.write("whitelist.json", &listed.to_string());
    let (instance, addr) = started(&lists, "").await;
    let mut management = connect(addr).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let (mut cat, _) = join(&instance, "Cat").await;
    let (mut dan, _) = join(&instance, "Dan").await;

    // Without enforcement, turning the whitelist on keeps everyone.
    set(&mut management, "use_allowlist", json!(true)).await;
    kept(&mut cat, "Cat").await;
    set(&mut management, "enforce_allowlist", json!(true)).await;
    sent_away(&mut cat).await;
    // As in vanilla, an operator who is not listed goes too.
    sent_away(&mut ann).await;
    kept(&mut bob, "Bob").await;

    let remove = json!([{ "name": "Bob" }]);
    result(&mut management, "allowlist/remove", remove).await;
    sent_away(&mut bob).await;
    kept(&mut dan, "Dan").await;
    instance.command("whitelist remove Dan");
    sent_away(&mut dan).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_new_operator_gets_the_configured_level() {
    let lists = Lists::new("session-level");
    let (instance, addr) = started(&lists, "").await;
    let mut management = connect(addr).await;
    set(&mut management, "operator_user_permission_level", json!(2)).await;
    let over = management
        .call_with(
            "serversettings/operator_user_permission_level/set",
            json!(5),
        )
        .await;
    assert_eq!(over["error"]["code"], -32602, "{over}");

    let add = json!([{ "player": { "name": "Cat" } }]);
    let ops = result(&mut management, "operators/add", add).await;
    let level = |ops: &Value, name: &str| {
        let all = ops.as_array().unwrap();
        all.iter().find(|o| o["player"]["name"] == name).unwrap()["permissionLevel"].clone()
    };
    assert_eq!(level(&ops, "Cat"), 2);
    let _bob = join(&instance, "Bob").await;
    instance.command("op Bob");
    let with_bob = async {
        loop {
            let ops = management.call("minecraft:operators").await["result"].clone();
            if ops.to_string().contains("Bob") {
                return ops;
            }
            clock::sleep(Duration::from_millis(50)).await;
        }
    };
    let ops = tokio::time::timeout(Duration::from_secs(10), with_bob)
        .await
        .unwrap();
    assert_eq!(level(&ops, "Bob"), 2);
    instance.shutdown().await;
}

/// Takes a little over a minute: the setting counts in minutes.
#[tokio::test]
async fn an_idle_player_is_kicked_and_a_walking_one_stays() {
    let lists = Lists::new("session-idle");
    let (instance, _) = started(&lists, "player-idle-timeout = 1").await;
    let (mut walker, joined) = join(&instance, "Ann").await;
    let (mut idler, _) = join(&instance, "Bob").await;
    let (x, y, z) = joined.position;
    let slice = Duration::from_secs(2);
    let start = clock::now();
    let (mut step, mut turn) = (0.0, 0.0);
    let why = loop {
        assert!(
            clock::since(start) < Duration::from_secs(90),
            "Bob was kept"
        );
        (step, turn) = (1.0 - step, 90.0 - turn);
        walker.move_to(x + step, y, z).await.unwrap();
        // Turning the head is no action.
        idler.look(turn, 0.0).await.unwrap();
        let walking = walker.keep_alive_for(slice, true).await.unwrap();
        assert!(matches!(walking, KeptAlive::Open(_)), "{walking:?}");
        if let KeptAlive::Disconnected(why) = idler.keep_alive_for(slice, true).await.unwrap() {
            break why;
        }
    };
    assert_eq!(why, "multiplayer.disconnect.idling");
    assert!(
        clock::since(start) > Duration::from_secs(55),
        "Bob went early"
    );
    instance.shutdown().await;
}
