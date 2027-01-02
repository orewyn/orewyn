//! Those who are unlisted from everyone are left out of the server list ping, Query and
//! `waypoint list` (ADR-0363).

use crate::common;
use crate::common::clock;
use crate::common::scene;
use crate::query::{ask, socket, stat, token};

use std::time::Duration;

use common::answers::up_to_now;
use common::clients::only;
use common::lists::run;
use common::movement::PATIENCE;
use common::plugins;
use common::rcon::Rcon;
use common::worlds::{TWO_WORLDS, join, message, none_in, until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::WaypointOperation;
use orewyn::tools::testclient::{Seen, TestClient};

const CONFIG: &str = "\n[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n\
    [query]\nenabled = true\n";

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

/// The full stat of Query.
async fn full_stat(instance: &Instance) -> String {
    let asker = socket(instance.query_addr().unwrap()).await;
    let token = token(&asker).await;
    let full = ask(&asker, &stat(token, true)).await.unwrap();
    String::from_utf8_lossy(&full).into_owned()
}

/// Whether the full stat `full` names exactly `names`.
fn names_exactly(full: &str, names: &[&str]) -> bool {
    let players = names.join("\0");
    let end = format!("\u{1}player_\0\0{players}\0\0");
    let online = format!("numplayers\0{}\0", names.len());
    full.ends_with(&end) && full.contains(&online)
}

/// What `viewer` is told about its locator bar: it waits for the first change, and then a
/// while, for any more.
async fn bar(viewer: &mut TestClient) -> Vec<WaypointOperation> {
    let changed = |s: &Seen| matches!(s, Seen::Waypoint(_));
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let mut seen = until(viewer, read, |got| got.iter().any(changed)).await;
    seen.extend(none_in(viewer, 600, read, changed).await);
    let waypoints = seen.into_iter().filter_map(|s| match s {
        Seen::Waypoint(w) => Some(w.operation),
        _ => None,
    });
    waypoints.collect()
}

/// Checks that the ping and `viewer`'s `waypoint list` name exactly `names`. The ping may
/// follow the change a tick later.
async fn named(instance: &Instance, viewer: &mut TestClient, names: &[&str]) {
    let count = names.len();
    let owned = names.iter().map(|n| (*n).to_owned()).collect();
    let want = (count as u64, owned);
    let deadline = clock::now() + PATIENCE;
    let mut got = ping(instance).await;
    while got != want && clock::now() < deadline {
        clock::sleep(Duration::from_millis(50)).await;
        got = ping(instance).await;
    }
    assert_eq!(got, want);

    let list = format!("{count} waypoint(s) in orewyn:lobby: {}", names.join(", "));
    let got = run(viewer, "waypoint list").await;
    assert!(got.contains(&message(&list)), "{got:?}");
}

#[tokio::test]
async fn a_vanished_player_is_not_named_until_it_is_shown_again() {
    // Each client waits while the other one asks, longer than the worlds give it to
    // answer a keep-alive.
    let worlds = TWO_WORLDS.replace("timeout-ms = 4000", "timeout-ms = 60000");
    // `op` writes its file, which must not be the one in the crate.
    let dir = tempfile::tempdir().unwrap();
    let ops = dir.path().join("ops.json");
    let extra = format!("ops-file = {ops:?}\n{worlds}{CONFIG}");
    let instance = plugins::start(&scene::add(only("test:hide")), &extra).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    instance.command("op Ann");
    up_to_now(&instance, &mut ann).await;
    named(&instance, &mut ann, &["Ann", "Bob"]).await;

    up_to_now(&instance, &mut ann).await;
    bob.command("vis vanish").await.unwrap();
    // Nobody moves: the rule alone takes Bob off the bar.
    assert_eq!(bar(&mut ann).await, [WaypointOperation::Untrack]);
    named(&instance, &mut ann, &["Ann"]).await;
    let full = full_stat(&instance).await;
    assert!(names_exactly(&full, &["Ann"]), "{full:?}");
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login("eight888").await.unwrap());
    let said = console.run("list").await;
    assert!(said.ends_with("online: Ann, Bob"), "{said}");

    // The rule lasts across a reconnect.
    drop(bob);
    let deadline = clock::now() + PATIENCE;
    while console.run("list").await.contains("Bob") {
        assert!(clock::now() < deadline, "Bob did not leave");
        clock::sleep(Duration::from_millis(50)).await;
    }
    (bob, _) = join(&instance, "Bob").await;
    // The ticks in which the ping would name Bob if the rule did not hold.
    clock::ticks_pass(&instance, 12).await;
    assert_eq!(ping(&instance).await, (1, vec!["Ann".to_owned()]));

    up_to_now(&instance, &mut ann).await;
    bob.command("vis back").await.unwrap();
    assert_eq!(bar(&mut ann).await, [WaypointOperation::Track]);
    named(&instance, &mut ann, &["Ann", "Bob"]).await;
    // Vanilla keeps the full stat for five seconds.
    let deadline = clock::now() + PATIENCE;
    let mut full = full_stat(&instance).await;
    while !names_exactly(&full, &["Ann", "Bob"]) && clock::now() < deadline {
        clock::sleep(Duration::from_millis(200)).await;
        full = full_stat(&instance).await;
    }
    assert!(names_exactly(&full, &["Ann", "Bob"]), "{full:?}");
    instance.shutdown().await;
}
