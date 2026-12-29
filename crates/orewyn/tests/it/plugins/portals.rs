//! `orewyn:player/portal`: a plugin cancels a travel through a portal or sends the player to
//! another world (milestone 0.2.3).

use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use std::time::Duration;

use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::building::{joined, state};
use common::clients::only;
use common::plugins;
use common::portals::{Arrival, becomes, build_frame, click, light, start, worlds};
use common::worlds::seen;

/// In the portal block at x = 1 of the frame.
const STAND: (f64, f64, f64) = (2.0, 64.0, 3.5);
/// In the portal block at x = 2.
const EAST: (f64, f64, f64) = (2.5, 64.0, 3.5);

async fn enter(client: &mut TestClient, (x, y, z): (f64, f64, f64)) {
    client.move_to(x, y, z).await.unwrap();
}

/// Waits for a world change to a spawn point, which the respawn itself names.
async fn arrives_at_spawn(client: &mut TestClient) -> Arrival {
    for _ in 0..600 {
        let next = client.next_seen(Duration::from_millis(100)).await.unwrap();
        if let Some(Seen::Respawn {
            dimension,
            position,
            ..
        }) = next
        {
            return Arrival {
                dimension,
                position,
            };
        }
    }
    panic!("no respawn");
}

fn assert_stayed(got: &[Seen]) {
    assert!(
        !got.iter().any(|s| matches!(s, Seen::Respawn { .. })),
        "{got:?}"
    );
}

#[tokio::test]
async fn a_cancelled_travel_leaves_the_player_in_the_portals_world() {
    let save = tempfile::tempdir().unwrap();
    let dir = only("test:portal-stop");
    let config = plugins::config(&dir, &worlds(&save.path().join("world"), "creative"));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    enter(&mut ann, STAND).await;
    assert_stayed(&seen(&mut ann, 1500).await);
    // A travel is asked again, and cancelled again, after a step out and back.
    enter(&mut ann, (2.0, 64.0, 5.0)).await;
    seen(&mut ann, 1200).await;
    enter(&mut ann, STAND).await;
    assert_stayed(&seen(&mut ann, 1500).await);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sends_the_player_to_another_world() {
    let save = tempfile::tempdir().unwrap();
    let dir = only("test:portal-send");
    let config = plugins::config(&dir, &worlds(&save.path().join("world"), "creative"));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    enter(&mut ann, STAND).await;
    let got = seen(&mut ann, 5000).await;
    let went = got.iter().find_map(|s| match s {
        Seen::Respawn { dimension, .. } => Some(dimension.as_str()),
        _ => None,
    });
    assert_eq!(went, Some("orewyn:end"), "{got:?}");
    assert!(
        got.contains(&Seen::Message("Nether portal to orewyn:end".into())),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_target_that_does_not_exist_refuses_the_travel() {
    let save = tempfile::tempdir().unwrap();
    let dir = only("test:portal-send");
    let config = plugins::config(&dir, &worlds(&save.path().join("world"), "creative"));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    enter(&mut ann, EAST).await;
    assert_stayed(&seen(&mut ann, 1500).await);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_end_portal_sent_elsewhere_leads_to_that_worlds_spawn() {
    let save = tempfile::tempdir().unwrap();
    let dir = only("test:portal-send");
    let config = plugins::config(&dir, &worlds(&save.path().join("world"), "creative"));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    click(&mut ann, "blaze_rod", [0, 62, 4], BlockFace::Up).await;
    becomes(&mut ann, [0, 63, 4], state("end_portal")).await;
    enter(&mut ann, (0.5, 63.0, 4.5)).await;
    let there = arrives_at_spawn(&mut ann).await;
    assert_eq!(there.dimension, "orewyn:nether");
    assert_eq!(there.position, (0.5, 127.0, 0.5));
    instance.shutdown().await;
}

/// Enters an end portal with `vanilla:portals` off, and gives what the client saw.
async fn enter_end_portal_with_portals_off(plugin: &str) -> Vec<Seen> {
    let save = tempfile::tempdir().unwrap();
    let mut dir = only(plugin);
    dir.toggles.push(("vanilla:portals".to_owned(), false));
    let config = plugins::config(&dir, &worlds(&save.path().join("world"), "creative"));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    click(&mut ann, "blaze_rod", [0, 62, 4], BlockFace::Up).await;
    becomes(&mut ann, [0, 63, 4], state("end_portal")).await;
    enter(&mut ann, (0.5, 63.0, 4.5)).await;
    let got = seen(&mut ann, 3000).await;
    instance.shutdown().await;
    got
}

#[tokio::test]
async fn portals_off_still_names_the_linked_world_and_travels_nowhere() {
    let got = enter_end_portal_with_portals_off("test:portal-watch").await;
    assert!(
        got.contains(&Seen::Message("End portal would lead to orewyn:end".into())),
        "{got:?}"
    );
    assert_stayed(&got);
}

#[tokio::test]
async fn portals_off_does_not_travel_to_the_world_that_a_plugin_sets() {
    let got = enter_end_portal_with_portals_off("test:portal-send").await;
    assert!(
        got.contains(&Seen::Message("End portal to orewyn:nether".into())),
        "{got:?}"
    );
    assert_stayed(&got);
}
