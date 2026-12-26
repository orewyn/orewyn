//! Those who are unlisted from everyone are left out of the server list ping, Query and
//! `waypoint list` (ADR i0516).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;
use crate::query::{ask, socket, stat, token};

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::lists::run;
use common::plugins;
use common::rcon::Rcon;
use common::worlds::{TWO_WORLDS, join, message};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::WaypointOperation;
use orewyn::tools::testclient::{Seen, TestClient};

const CONFIG: &str = "\n[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n\
    [query]\nenabled = true\n";

/// Waits for the next tick and what it sends, while `client` stays connected.
async fn settle(client: &mut TestClient) {
    client.others_for(Duration::from_millis(600)).await.unwrap();
}

/// The online count and the sorted sample of the server list ping.
async fn ping(instance: &Instance) -> (u64, Vec<String>) {
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    let status = client.status().await.unwrap();
    let players = &status["players"];
    let sample = players["sample"].as_array().unwrap().iter();
    let mut names: Vec<String> = sample
        .map(|e| e["name"].as_str().unwrap().to_owned())
        .collect();
    names.sort();
    (players["online"].as_u64().unwrap(), names)
}

/// Checks that the full stat of Query names exactly `names`.
async fn queried(instance: &Instance, names: &[&str], when: &str) {
    let asker = socket(instance.query_addr().unwrap()).await;
    let token = token(&asker).await;
    let full = ask(&asker, &stat(token, true)).await.unwrap();
    let full = String::from_utf8_lossy(&full);
    let players = names.join("\0");
    let end = format!("\u{1}player_\0\0{players}\0\0");
    assert!(full.ends_with(&end), "{when}: {full:?}");
    let online = format!("numplayers\0{}\0", names.len());
    assert!(full.contains(&online), "{when}: {full:?}");
}

/// What `viewer` is told about its locator bar in the next ticks.
async fn bar(viewer: &mut TestClient) -> Vec<WaypointOperation> {
    let seen = viewer.seen_for(Duration::from_millis(600)).await.unwrap();
    let waypoints = seen.into_iter().filter_map(|s| match s {
        Seen::Waypoint(w) => Some(w.operation),
        _ => None,
    });
    waypoints.collect()
}

/// Checks that the ping and `viewer`'s `waypoint list` name exactly `names`.
async fn named(instance: &Instance, viewer: &mut TestClient, names: &[&str], when: &str) {
    let count = names.len();
    let owned = names.iter().map(|n| (*n).to_owned()).collect();
    assert_eq!(ping(instance).await, (count as u64, owned), "{when}");

    let list = format!("{count} waypoint(s) in orewyn:lobby: {}", names.join(", "));
    let got = run(viewer, "waypoint list").await;
    assert!(got.contains(&message(&list)), "{when}: {got:?}");
}

#[tokio::test]
async fn a_vanished_player_is_not_named_until_it_is_shown_again() {
    for scope in SCOPES {
        // Each client waits while the other one asks, longer than the worlds give it to
        // answer a keep-alive.
        let worlds = TWO_WORLDS.replace("timeout-ms = 4000", "timeout-ms = 60000");
        // `op` writes its file, which must not be the one in the crate.
        let dir = tempfile::tempdir().unwrap();
        let ops = dir.path().join("ops.json");
        let extra = format!("ops-file = {ops:?}\n{worlds}{CONFIG}");
        let instance = plugins::start(&only("test:hide", scope), &extra).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let (mut bob, _) = join(&instance, "Bob").await;
        instance.command("op Ann");
        settle(&mut ann).await;
        named(&instance, &mut ann, &["Ann", "Bob"], scope).await;

        ann.others_for(Duration::from_millis(100)).await.unwrap();
        bob.command("vis vanish").await.unwrap();
        // Nobody moves: the rule alone takes Bob off the bar.
        assert_eq!(bar(&mut ann).await, [WaypointOperation::Untrack], "{scope}");
        settle(&mut bob).await;
        named(&instance, &mut ann, &["Ann"], scope).await;
        queried(&instance, &["Ann"], scope).await;
        let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
        assert!(console.login("eight888").await.unwrap());
        let said = console.run("list").await;
        assert!(said.ends_with("online: Ann, Bob"), "{scope}: {said}");

        // The rule lasts across a reconnect.
        drop(bob);
        settle(&mut ann).await;
        (bob, _) = join(&instance, "Bob").await;
        settle(&mut bob).await;
        assert_eq!(
            ping(&instance).await,
            (1, vec!["Ann".to_owned()]),
            "{scope}"
        );

        ann.others_for(Duration::from_millis(100)).await.unwrap();
        bob.command("vis back").await.unwrap();
        assert_eq!(bar(&mut ann).await, [WaypointOperation::Track], "{scope}");
        settle(&mut bob).await;
        named(&instance, &mut ann, &["Ann", "Bob"], scope).await;
        // Vanilla keeps the full stat for five seconds.
        ann.others_for(Duration::from_millis(5100)).await.unwrap();
        queried(&instance, &["Ann", "Bob"], scope).await;
        instance.shutdown().await;
    }
}
