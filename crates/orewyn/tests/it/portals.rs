//! Nether and end portals (milestone 0.2.3): a player lights a frame, travels, and returns to
//! the same portal; the save holds the portals where vanilla looks for them.

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::storage::anvil::WorldFolder;
use orewyn::storage::anvil::poi::{PoiChunk, PoiSection};
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn_shared::world::behaviour::Pos;

use crate::common;
use common::answers::command_seen;
use common::building::{assert_blocks, joined, state, state_of};
use common::logs;
use common::portals::{INSIDE, arrives, becomes, build_frame, click, light, rested, save, start};
use common::worlds::{seen, seen_for_ticks};

/// Where the client stands in it.
const STAND: (f64, f64, f64) = (2.0, 64.0, 3.5);

async fn enter(client: &mut TestClient, (x, y, z): (f64, f64, f64)) {
    client.move_to(x, y, z).await.unwrap();
}

/// Steps out of the portal that the client arrived in and back into it.
async fn step_out_and_in(instance: &Instance, client: &mut TestClient, (x, y, z): (f64, f64, f64)) {
    client.move_to(x, y, z + 1.5).await.unwrap();
    rested(instance, client).await;
    client.move_to(x, y, z).await.unwrap();
}

fn assert_near(got: (f64, f64, f64), want: (f64, f64, f64)) {
    let off = [got.0 - want.0, got.1 - want.1, got.2 - want.2];
    assert!(
        off.iter().all(|d| d.abs() < 1.0e-6),
        "{got:?}, not {want:?}"
    );
}

/// The Nether portal blocks that the point of interest files of a dimension name.
fn indexed(path: &Path, dimension: &str, (x, _, z): (f64, f64, f64)) -> usize {
    let regions = WorldFolder::new(path).poi(dimension, false).unwrap();
    #[allow(clippy::cast_possible_truncation, reason = "a small position")]
    let chunk = |v: f64| v.floor() as i32 >> 4;
    let mut found = 0;
    for dx in -1..=1 {
        for dz in -1..=1 {
            let (cx, cz) = (chunk(x) + dx, chunk(z) + dz);
            let Some(nbt) = regions.read_nbt(cx, cz).unwrap() else {
                continue;
            };
            let poi = PoiChunk::decode(&nbt, "a test").unwrap();
            found += poi
                .sections
                .values()
                .flat_map(PoiSection::records)
                .filter(|r| r.kind == "minecraft:nether_portal")
                .count();
        }
    }
    found
}

#[tokio::test]
async fn a_player_lights_a_portal_travels_and_returns_to_the_same_one() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = save(&path, "creative");
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;

    enter(&mut ann, STAND).await;
    let nether = arrives(&mut ann).await;
    assert_eq!(nether.dimension, "orewyn:nether");
    let (x, y, z) = nether.position;
    #[allow(clippy::cast_possible_truncation, reason = "a small position")]
    let at = [x.floor() as i32, y.floor() as i32, z.floor() as i32];
    becomes(&mut ann, at, state_of("nether_portal[axis=x]")).await;
    // An eighth of the way, within the reach of the search and of a new portal.
    assert!(x.abs() < 24.0 && z.abs() < 24.0, "{nether:?}");
    // The player that stays in the portal does not travel again.
    let quiet = seen_for_ticks(&instance, &mut ann, 30).await;
    assert!(!quiet.iter().any(|s| matches!(s, Seen::Respawn { .. })));

    step_out_and_in(&instance, &mut ann, nether.position).await;
    let back = arrives(&mut ann).await;
    assert_eq!(back.dimension, "orewyn:world");
    assert_near(back.position, STAND);
    // Left in the portal, the player would travel as soon as it joins again.
    enter(&mut ann, (0.5, 63.0, 0.5)).await;
    seen(&mut ann, 500).await;
    drop(ann);
    instance.shutdown().await;
    assert_eq!(indexed(&path, "minecraft:overworld", STAND), 6);
    assert_eq!(indexed(&path, "minecraft:the_nether", nether.position), 6);

    // After a restart the search finds the portal in the index of chunks that are not loaded.
    // Another player, so that no saved position is restored.
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Bob").await;
    enter(&mut ann, STAND).await;
    let again = arrives(&mut ann).await;
    assert_near(again.position, nether.position);
    instance.shutdown().await;
}

#[tokio::test]
async fn survival_waits_in_the_portal_and_a_broken_frame_ends_it() {
    let dir = tempfile::tempdir().unwrap();
    let config = save(&dir.path().join("world"), "creative");
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    command_seen(&instance, &mut ann, "gamemode survival Ann").await;
    enter(&mut ann, STAND).await;
    let early = seen_for_ticks(&instance, &mut ann, 40).await;
    assert!(
        !early.iter().any(|s| matches!(s, Seen::Respawn { .. })),
        "{early:?}"
    );
    assert_eq!(arrives(&mut ann).await.dimension, "orewyn:nether");

    // Ann leaves standing in the Nether portal, in survival. After the restart Ann waits in
    // it again and comes back to the frame in the overworld.
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    becomes(&mut ann, INSIDE[0], state_of("nether_portal[axis=x]")).await;
    ann.dig(
        PlayerActionKind::StartDestroyBlock,
        [0, 65, 3],
        BlockFace::Up,
        2,
    )
    .await
    .unwrap();
    for at in INSIDE {
        becomes(&mut ann, at, state("air")).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn worlds_that_name_each_other_are_linked_across_folders() {
    let dir = tempfile::tempdir().unwrap();
    let mut config = save(&dir.path().join("world"), "creative");
    for w in &mut config.worlds.worlds {
        match w.id.as_str() {
            "orewyn:world" => w.nether = Some("orewyn:nether".to_owned()),
            "orewyn:nether" => w.path = dir.path().join("hell").display().to_string(),
            _ => {}
        }
    }
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    enter(&mut ann, STAND).await;
    let nether = arrives(&mut ann).await;
    assert_eq!(nether.dimension, "orewyn:nether");
    step_out_and_in(&instance, &mut ann, nether.position).await;
    let back = arrives(&mut ann).await;
    assert_eq!(back.dimension, "orewyn:world");
    assert_near(back.position, STAND);
    instance.shutdown().await;
}

/// Where the eyes go: each frame with the way a player looks to place it, so that it faces
/// into the ring around (0, 63, 4).
pub(crate) fn ring() -> Vec<(Pos, f32)> {
    (-1..=1)
        .flat_map(|i| {
            [
                ([i, 63, 2], 180.0),
                ([i, 63, 6], 0.0),
                ([-2, 63, 4 + i], 90.0),
                ([2, 63, 4 + i], -90.0),
            ]
        })
        .collect()
}

#[tokio::test]
async fn twelve_eyes_open_an_end_portal_and_one_in_the_end_leads_back() {
    let dir = tempfile::tempdir().unwrap();
    let config = save(&dir.path().join("world"), "creative");
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    for ([x, y, z], yaw) in ring() {
        ann.look(yaw, 45.0).await.unwrap();
        click(&mut ann, "end_portal_frame", [x, y - 1, z], BlockFace::Up).await;
    }
    for (at, _) in ring() {
        click(&mut ann, "ender_eye", at, BlockFace::Up).await;
    }
    for (x, z) in (-1..=1).flat_map(|x| (3..=5).map(move |z| (x, z))) {
        becomes(&mut ann, [x, 63, z], state("end_portal")).await;
    }

    enter(&mut ann, (0.5, 63.0, 4.5)).await;
    let end = arrives(&mut ann).await;
    assert_eq!(end.dimension, "orewyn:end");
    assert_near(end.position, (100.5, 49.0, 0.5));
    becomes(&mut ann, [100, 48, 0], state("obsidian")).await;
    assert_blocks(
        &ann,
        &[
            ([100, 50, 0], state("air")),
            ([102, 48, 2], state("obsidian")),
        ],
    );

    click(&mut ann, "blaze_rod", [101, 48, 0], BlockFace::Up).await;
    becomes(&mut ann, [101, 49, 0], state("end_portal")).await;
    rested(&instance, &mut ann).await;
    enter(&mut ann, (101.5, 49.0, 0.5)).await;
    for _ in 0..600 {
        let next = ann.next_seen(Duration::from_millis(100)).await.unwrap();
        if let Some(Seen::Respawn {
            dimension,
            position,
            ..
        }) = next
        {
            assert_eq!(dimension, "orewyn:world");
            assert_near(position, (0.5, 63.0, 0.5));
            instance.shutdown().await;
            return;
        }
    }
    panic!("no way back: {:#?}", logs::lines());
}
