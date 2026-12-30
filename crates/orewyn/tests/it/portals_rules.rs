//! The game rules of Nether portals (milestone 0.5.2).

use crate::common;

use common::answers::command_seen;
use common::building::joined;
use common::portals::{arrives, build_frame, light, save, start};
use common::worlds::seen_for_ticks;
use orewyn::tools::testclient::Seen;

/// Where the client stands in the portal of `build_frame`.
const STAND: (f64, f64, f64) = (2.0, 64.0, 3.5);

#[tokio::test]
async fn the_portal_rules_decide_who_travels_and_when() {
    let dir = tempfile::tempdir().unwrap();
    let config = save(&dir.path().join("world"), "creative");
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    let stays = |got: Vec<Seen>| !got.iter().any(|s| matches!(s, Seen::Respawn { .. }));
    let off = "gamerule allow_entering_nether_using_portals false";
    command_seen(&instance, &mut ann, off).await;
    ann.move_to(STAND.0, STAND.1, STAND.2).await.unwrap();
    assert!(stays(seen_for_ticks(&instance, &mut ann, 30).await));
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    seen_for_ticks(&instance, &mut ann, 30).await;

    instance.command("gamerule allow_entering_nether_using_portals true");
    let long = "gamerule players_nether_portal_creative_delay 100000";
    command_seen(&instance, &mut ann, long).await;
    ann.move_to(STAND.0, STAND.1, STAND.2).await.unwrap();
    assert!(stays(seen_for_ticks(&instance, &mut ann, 30).await));
    instance.command("gamerule players_nether_portal_creative_delay 0");
    assert_eq!(arrives(&mut ann).await.dimension, "orewyn:nether");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_default_delay_holds_a_survival_player() {
    let dir = tempfile::tempdir().unwrap();
    let config = save(&dir.path().join("world"), "creative");
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    instance.command("gamerule players_nether_portal_default_delay 100000");
    command_seen(&instance, &mut ann, "gamemode survival Ann").await;
    ann.move_to(STAND.0, STAND.1, STAND.2).await.unwrap();
    // Longer than the four seconds of vanilla's default.
    let got = seen_for_ticks(&instance, &mut ann, 120).await;
    assert!(!got.iter().any(|s| matches!(s, Seen::Respawn { .. })));
    instance.command("gamerule players_nether_portal_default_delay 0");
    assert_eq!(arrives(&mut ann).await.dimension, "orewyn:nether");
    instance.shutdown().await;
}
