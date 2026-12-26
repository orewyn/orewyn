//! `worldborder`: players are told the border, are set back when they cross it, cannot change
//! blocks outside it, and find it again after a restart (milestone 0.5.2).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{assert_blocks, dig, joined, place, start, state, world};
use common::logs;
use common::movement::{setbacks, teleport, walk, walk_until};
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::storage::anvil::WorldFolder;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind::StartDestroyBlock as Start;
use orewyn::tools::testclient::{Fought, TestClient};
use std::time::Duration;

/// Runs a console line, lets the client hear what follows, and says whether it was answered.
async fn answers(instance: &Instance, client: &mut TestClient, line: &str, answer: &str) -> bool {
    let from = logs::lines().len();
    instance.command(line);
    seen(client, 400).await;
    logs::has_line_since(from, &[answer])
}

/// The centre, the width, the width it moves to and the ticks left, as the client was told.
fn told(client: &TestClient) -> (f64, f64, f64, f64, i64) {
    let b = client.border().unwrap();
    (
        b.new_center_x,
        b.new_center_z,
        b.old_size,
        b.new_size,
        b.lerp_time.0,
    )
}

#[tokio::test]
async fn the_border_is_told_stops_players_and_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    let extra = world("creative", 0.5, Some(dir.path()));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 400).await;
    let full = 59_999_968.0;
    assert_eq!(told(&ann), (0.0, 0.0, full, full, 0));

    for (line, answer) in [
        ("worldborder center 0.0 0.0", "already centered there"),
        (
            "worldborder set 10",
            "Set the world border to 10.0 block(s) wide",
        ),
        ("worldborder set 10", "already that size"),
        ("worldborder set 0.5", "cannot be smaller than 1 block"),
        ("worldborder add 1e9", "cannot be bigger than"),
        ("worldborder center 4e7 0", "cannot be further out"),
        (
            "worldborder damage buffer 2",
            "damage buffer to 2.00 block(s)",
        ),
        ("worldborder damage amount -1", "must not be less than 0.0"),
        (
            "worldborder warning distance 3",
            "warning distance to 3 block(s)",
        ),
        (
            "worldborder warning time 10s",
            "warning time to 10 second(s)",
        ),
        ("worldborder get", "currently 10 block(s) wide"),
    ] {
        assert!(answers(&instance, &mut ann, line, answer).await, "{line}");
    }
    assert_eq!(told(&ann), (0.0, 0.0, 10.0, 10.0, 0));
    let packet = ann.border().unwrap();
    assert_eq!((packet.warning_blocks.0, packet.warning_time.0), (3, 200));

    // Inside, a move is free; one across the edge is set back.
    let got = walk(&mut ann, &[[4.5, 63.0, 0.5]]).await;
    assert!(setbacks(&mut ann, &got).await.is_empty());
    let got = walk_until(&mut ann, &[[5.5, 63.0, 0.5]], teleport).await;
    assert_eq!(setbacks(&mut ann, &got).await, [(4.5, 63.0, 0.5)]);

    // Blocks outside stay as they are: x = 5 is the first block beyond the east edge.
    dig(&mut ann, Start, [5, 62, 0], 1).await;
    place(&mut ann, "stone", [5, 62, 0], 2).await;
    dig(&mut ann, Start, [4, 62, 0], 3).await;
    seen(&mut ann, 800).await;
    assert_blocks(
        &ann,
        &[
            ([5, 62, 0], state("stone")),
            ([5, 63, 0], state("air")),
            ([4, 62, 0], state("air")),
        ],
    );

    // Who the border closes in on moves freely, to get back.
    instance.command("worldborder set 4");
    seen(&mut ann, 400).await;
    let got = walk(&mut ann, &[[3.5, 63.0, 0.5]]).await;
    assert!(setbacks(&mut ann, &got).await.is_empty());

    assert!(answers(&instance, &mut ann, "worldborder add 100 1000s", "Growing").await);
    let (_, _, now, to, left) = told(&ann);
    assert!(
        now < 5.0 && (to - 104.0).abs() < f64::EPSILON && left > 19_000,
        "{now} {to} {left}"
    );
    drop(ann);
    instance.shutdown().await;

    let saved = WorldFolder::new(dir.path())
        .read_world_border("minecraft:overworld")
        .unwrap()
        .unwrap()
        .settings();
    assert!((saved.lerp_target - 104.0).abs() < f64::EPSILON && saved.lerp_time > 0);
    assert!(saved.size > 4.0 && saved.lerp_time < 20_000, "{saved:?}");
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 400).await;
    let (_, _, _, to, left) = told(&ann);
    assert!((to - 104.0).abs() < f64::EPSILON && left > 0);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_world_that_checks_moves_keeps_the_border_too() {
    let extra = format!(
        "{}physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\n",
        world("survival", 0.5, None)
    );
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("worldborder set 10");
    seen(&mut ann, 400).await;
    let got = walk_until(&mut ann, &[[4.5, 63.0, 0.5], [5.5, 63.0, 0.5]], teleport).await;
    assert_eq!(setbacks(&mut ann, &got).await, [(4.5, 63.0, 0.5)]);
    instance.shutdown().await;
}

#[tokio::test]
async fn past_the_safe_zone_the_border_hurts_by_the_distance() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // The border runs from x = 5.5: the player at x = 0.5 is five blocks out, as far as
    // the safe zone reaches.
    // A fed player would heal between two hits.
    instance.command("gamerule natural_health_regeneration false");
    instance.command("worldborder damage amount 1");
    instance.command("worldborder center 10 0");
    instance.command("worldborder set 10");
    assert_eq!(healths(&mut ann, 1000).await, Vec::<f32>::new());
    // A safe zone of 2 leaves three blocks, so three damage, and again once the
    // invulnerability is over.
    instance.command("worldborder damage buffer 2");
    let health = healths(&mut ann, 1500).await;
    assert!(health.starts_with(&[17.0, 14.0]), "{health:?}");
    instance.shutdown().await;
}

/// The health that the client is shown in `ms` milliseconds.
async fn healths(client: &mut TestClient, ms: u64) -> Vec<f32> {
    let got = client.fought_for(Duration::from_millis(ms)).await.unwrap();
    got.iter()
        .filter_map(|f| match f {
            Fought::Health(h) => Some(*h),
            _ => None,
        })
        .collect()
}
