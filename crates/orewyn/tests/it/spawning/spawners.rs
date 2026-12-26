//! Monster spawners: mobs appear around one while a player is near, by the settings that its
//! block entity holds (ADR i1274).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::building::{joined, start, world};
use common::worlds::seen;
use orewyn::tools::testclient::Seen;

/// A flat stone world in which only spawners make mobs, at noon.
async fn arena(mode: &str) -> (Instance, TestClient) {
    let config = world(mode, 0.5, None).replace(
        "generator",
        "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator",
    );
    let instance = start(&config, "stone").await;
    instance.command("gamerule spawn_mobs false");
    instance.command("gamerule advance_time false");
    instance.command("time set noon");
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

/// Places a spawner of `kind` at `x`, 63, 0, which spawns each second, with `more` settings.
fn place(instance: &Instance, x: i32, kind: &str, more: &str) {
    instance.command(&format!(
        "setblock {x} 63 0 spawner{{SpawnData:{{entity:{{id:\"minecraft:{kind}\"}}}},\
         Delay:10,MinSpawnDelay:20,MaxSpawnDelay:20{more}}}"
    ));
}

async fn watch(ann: &mut TestClient, seconds: u64) -> Vec<Other> {
    ann.others_for(Duration::from_secs(seconds)).await.unwrap()
}

#[tokio::test]
async fn a_spawner_spawns_around_itself_up_to_its_limit() {
    let (instance, mut ann) = arena("creative").await;
    place(&instance, 4, "silverfish", ",MaxNearbyEntities:3");
    let mut seen = next(&mut ann, |s| !spawned(s, "silverfish").is_empty()).await;
    seen.extend(watch(&mut ann, 4).await);
    assert_eq!(spawned(&seen, "silverfish").len(), 3, "{seen:#?}");
    for o in &seen {
        if let Other::Spawned { position, .. } = o {
            let (x, y, z) = *position;
            assert!((x - 4.5).abs() <= 4.0 && z.abs() <= 4.5, "{x} {y} {z}");
        }
    }
    let (_, data) = ann.block_entity_at(4, 63, 0).expect("the block entity");
    let data = format!("{data:?}");
    assert!(data.contains("minecraft:silverfish"), "{data}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_spawn_shows_smoke_and_starts_the_spinning_mob_again() {
    let (instance, mut ann) = arena("creative").await;
    place(&instance, 4, "silverfish", "");
    let heard = seen(&mut ann, 3_000).await;
    let smoke = |s: &Seen| matches!(s, Seen::LevelEvent(2004, (4, 63, 0), ..));
    assert!(heard.iter().any(smoke), "{heard:#?}");
    let reset = |s: &Seen| matches!(s, Seen::BlockEvent((4, 63, 0), 1, 0, _));
    assert!(heard.iter().any(reset), "{heard:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_spawner_rests_until_a_player_is_in_its_range() {
    let (instance, mut ann) = arena("creative").await;
    place(&instance, 10, "silverfish", ",RequiredPlayerRange:4");
    let seen = watch(&mut ann, 2).await;
    assert!(spawned(&seen, "silverfish").is_empty(), "{seen:#?}");
    instance.command("tp Ann 8.5 63 0.5");
    next(&mut ann, |s| !spawned(s, "silverfish").is_empty()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_game_rule_stops_spawners() {
    let (instance, mut ann) = arena("creative").await;
    instance.command("gamerule spawner_blocks_work false");
    place(&instance, 4, "silverfish", "");
    let seen = watch(&mut ann, 2).await;
    assert!(spawned(&seen, "silverfish").is_empty(), "{seen:#?}");
    instance.command("gamerule spawner_blocks_work true");
    next(&mut ann, |s| !spawned(s, "silverfish").is_empty()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_spawned_monster_needs_the_dark() {
    let (instance, mut ann) = arena("creative").await;
    place(&instance, 4, "zombie", "");
    let seen = watch(&mut ann, 3).await;
    assert!(spawned(&seen, "zombie").is_empty(), "{seen:#?}");
    instance.command("time set midnight");
    next(&mut ann, |s| !spawned(s, "zombie").is_empty()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_spawn_egg_changes_what_a_spawner_spawns() {
    let (instance, mut ann) = arena("survival").await;
    instance.command("gamerule spawner_blocks_work false");
    place(&instance, 2, "cow", "");
    instance.command("give Ann silverfish_spawn_egg");
    watch(&mut ann, 1).await;
    instance.command("gamerule spawner_blocks_work true");
    ann.use_item_on([2, 63, 0], BlockFace::Up, 1).await.unwrap();
    let seen = next(&mut ann, |s| !spawned(s, "silverfish").is_empty()).await;
    assert!(spawned(&seen, "cow").is_empty(), "{seen:#?}");
    let (_, data) = ann.block_entity_at(2, 63, 0).expect("the block entity");
    assert!(format!("{data:?}").contains("minecraft:silverfish"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_slime_spawner_needs_no_slime_chunk() {
    let (instance, mut ann) = arena("creative").await;
    place(&instance, 4, "slime", "");
    next(&mut ann, |s| !spawned(s, "slime").is_empty()).await;
    instance.shutdown().await;
}
