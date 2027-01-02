//! `host:players` waypoints: a plugin lists what is on the locator bar and changes how a
//! player's waypoint is drawn (issue 1737).

use crate::common::scene;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::answers::{seen_until, up_to_now};
use common::movement::PATIENCE;
use common::plugins;
use common::worlds::{join, until};

// Without physics the player is sent no chunks in this world.
const WORLD: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [worlds]\ndefault = \"orewyn:world\"\nview-distance = 2\n\
    [worlds.\"orewyn:world\"]\nspawn = [0.5, 64.0, 0.5]\nphysics = \"vanilla:physics\"\n";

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

/// Waits until the client is told of a waypoint drawn as `want`.
async fn painted(client: &mut TestClient, want: &(Option<[u8; 3]>, String)) {
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(client, read, |got| icons(got).contains(want)).await;
    assert!(icons(&got).contains(want), "{got:?}");
}

/// The reply to `/body what`.
async fn ask(client: &mut TestClient, what: &str) -> String {
    client.command(&format!("body {what}")).await.unwrap();
    // An earlier command may confirm only now.
    let reply = |s: &Seen| match s {
        Seen::Message(m) if !m.starts_with("done ") => Some(m.clone()),
        _ => None,
    };
    let got = seen_until(client, |got| got.iter().any(|s| reply(s).is_some())).await;
    got.iter().find_map(reply).expect("a reply")
}

/// Waits for the chunks around a client, and says what it got when they do not come.
async fn loaded(client: &mut TestClient) {
    if !client.wait_for_chunks(25, PATIENCE).await.unwrap() {
        let chunks = client.chunk_positions();
        panic!(
            "{} chunks {chunks:?}, centre {:?}, radius {:?}",
            chunks.len(),
            client.view_center(),
            client.view_radius()
        );
    }
}

#[tokio::test]
async fn a_client_sees_the_waypoint_that_a_plugin_changed() {
    let dir = scene::add(plugins::package_of("orewyn_test_vitals"));
    let instance = plugins::start(&dir, WORLD).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    loaded(&mut ann).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    loaded(&mut bob).await;
    up_to_now(&instance, &mut bob).await;
    up_to_now(&instance, &mut ann).await;

    ann.command("body paint").await.unwrap();
    let bowtie = (Some([0x12, 0x34, 0x56]), "minecraft:bowtie".to_owned());
    painted(&mut bob, &bowtie).await;

    let listed = ask(&mut ann, "waypoints").await;
    assert_eq!(
        listed,
        "waypoints Ann=123456,minecraft:bowtie Bob=none,minecraft:default"
    );

    ann.command("body unpaint").await.unwrap();
    painted(&mut bob, &(None, "minecraft:default".to_owned())).await;

    let refused = ask(&mut ann, "misprint").await;
    assert!(
        refused.contains("0xffffff") && refused.contains("a style is an ID"),
        "{refused}"
    );
}
