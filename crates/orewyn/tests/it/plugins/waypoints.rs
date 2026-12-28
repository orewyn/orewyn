//! `host:players` waypoints: a plugin lists what is on the locator bar and changes how a
//! player's waypoint is drawn (issue 1737).

use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::movement::PATIENCE;
use common::plugins;
use common::worlds::{join, seen};

const WORLD: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [worlds]\ndefault = \"orewyn:world\"\nview-distance = 2\n\
    [worlds.\"orewyn:world\"]\nspawn = [0.5, 64.0, 0.5]\n";

/// The colour and style of each waypoint that the client was told of.
fn icons(seen: &[Seen]) -> Vec<(Option<[u8; 3]>, String)> {
    let waypoints = seen.iter().filter_map(|s| match s {
        Seen::Waypoint(w) => Some(&w.waypoint.icon),
        _ => None,
    });
    waypoints
        .map(|icon| (icon.color, icon.style.to_string()))
        .collect()
}

/// The reply to `/body what`.
async fn ask(client: &mut TestClient, what: &str) -> String {
    client.command(&format!("body {what}")).await.unwrap();
    let got = seen(client, 700).await;
    let said = got.iter().find_map(|s| match s {
        Seen::Message(m) => Some(m.clone()),
        _ => None,
    });
    said.unwrap_or_else(|| panic!("no reply to {what}: {got:?}"))
}

#[tokio::test]
async fn a_client_sees_the_waypoint_that_a_plugin_changed() {
    let dir = plugins::package_of("orewyn_test_vitals");
    let instance = plugins::start(&dir, WORLD).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert!(ann.wait_for_chunks(25, PATIENCE).await.unwrap());
    let (mut bob, _) = join(&instance, "Bob").await;
    assert!(bob.wait_for_chunks(25, PATIENCE).await.unwrap());
    seen(&mut bob, 500).await;
    seen(&mut ann, 500).await;

    ann.command("body paint").await.unwrap();
    let painted = (Some([0x12, 0x34, 0x56]), "minecraft:bowtie".to_owned());
    let got = icons(&seen(&mut bob, 700).await);
    assert!(got.contains(&painted), "{got:?}");

    let listed = ask(&mut ann, "waypoints").await;
    assert_eq!(
        listed,
        "waypoints Ann=123456,minecraft:bowtie Bob=none,minecraft:default"
    );

    ann.command("body unpaint").await.unwrap();
    let got = icons(&seen(&mut bob, 700).await);
    assert!(
        got.contains(&(None, "minecraft:default".to_owned())),
        "{got:?}"
    );

    let refused = ask(&mut ann, "misprint").await;
    assert!(
        refused.contains("0xffffff") && refused.contains("a style is an ID"),
        "{refused}"
    );
}
