//! Monster spawners: mobs appear around one while a player is near, by the settings that its
//! block entity holds (ADR-0505).

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::building::{joined, mob_world, passes, start};
use common::holds::given;
use common::mobs::shown;
use common::worlds::{others_until, stays, until};
use orewyn::tools::testclient::Seen;

/// A flat stone world in which only spawners make mobs, at noon.
async fn arena(mode: &str) -> (Instance, TestClient) {
    let config = mob_world(mode);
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

#[tokio::test]
async fn a_spawner_spawns_around_itself_up_to_its_limit() {
    let (instance, mut ann) = arena("creative").await;
    place(&instance, 4, "silverfish", ",MaxNearbyEntities:3");
    let seen = others_until(&mut ann, |s| spawned(s, "silverfish").len() >= 3).await;
    assert_eq!(spawned(&seen, "silverfish").len(), 3, "{seen:#?}");
    for o in &seen {
        if let Other::Spawned { position, .. } = o {
            let (x, y, z) = *position;
            assert!((x - 4.5).abs() <= 4.0 && z.abs() <= 4.5, "{x} {y} {z}");
        }
    }
    stays(&mut ann, 4_000, |c| shown(c, "silverfish") == 3).await;
    let (_, data) = ann.block_entity_at(4, 63, 0).expect("the block entity");
    let data = format!("{data:?}");
    assert!(data.contains("minecraft:silverfish"), "{data}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_spawn_shows_smoke_and_starts_the_spinning_mob_again() {
    let (instance, mut ann) = arena("creative").await;
    place(&instance, 4, "silverfish", "");
    let smoke = |s: &Seen| matches!(s, Seen::LevelEvent(2004, (4, 63, 0), ..));
    let reset = |s: &Seen| matches!(s, Seen::BlockEvent((4, 63, 0), 1, 0, _));
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let both = |got: &[Seen]| got.iter().any(smoke) && got.iter().any(reset);
    let heard = until(&mut ann, read, both).await;
    assert!(heard.iter().any(smoke), "{heard:#?}");
    assert!(heard.iter().any(reset), "{heard:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_spawner_rests_until_a_player_is_in_its_range() {
    let (instance, mut ann) = arena("creative").await;
    place(&instance, 10, "silverfish", ",RequiredPlayerRange:4");
    passes(&mut ann, [10, 63, 0], "spawner").await;
    stays(&mut ann, 2_000, |c| shown(c, "silverfish") == 0).await;
    instance.command("tp Ann 8.5 63 0.5");
    next(&mut ann, |s| !spawned(s, "silverfish").is_empty()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_game_rule_stops_spawners() {
    let (instance, mut ann) = arena("creative").await;
    instance.command("gamerule spawner_blocks_work false");
    place(&instance, 4, "silverfish", "");
    passes(&mut ann, [4, 63, 0], "spawner").await;
    stays(&mut ann, 2_000, |c| shown(c, "silverfish") == 0).await;
    instance.command("gamerule spawner_blocks_work true");
    next(&mut ann, |s| !spawned(s, "silverfish").is_empty()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_spawned_monster_needs_the_dark() {
    let (instance, mut ann) = arena("creative").await;
    place(&instance, 4, "zombie", "");
    passes(&mut ann, [4, 63, 0], "spawner").await;
    stays(&mut ann, 3_000, |c| shown(c, "zombie") == 0).await;
    instance.command("time set midnight");
    next(&mut ann, |s| !spawned(s, "zombie").is_empty()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_spawn_egg_changes_what_a_spawner_spawns() {
    let (instance, mut ann) = arena("survival").await;
    instance.command("gamerule spawner_blocks_work false");
    place(&instance, 2, "cow", "");
    given(&instance, &mut ann, "Ann", "silverfish_spawn_egg").await;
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
