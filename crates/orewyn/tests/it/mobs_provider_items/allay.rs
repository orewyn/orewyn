//! What a provider of mobs needs to run allays (`test:herd`): a client hands an allay an item
//! and takes it back, sees it go to more of what it holds and to a note block that plays,
//! dance to a jukebox, and make another one.

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, EntityDataValue, InteractionHand, PlayerActionKind,
};
use orewyn::tools::testclient::{Other, TestClient};

use super::{MAIN_HAND, holds, window, worn};
use crate::common::building::{dig, item};
use crate::common::mobs::dropped;
use crate::common::plugins;
use crate::common::worlds::{entity_kind, join, no_others_for, others_until};

/// The metadata index of whether an allay dances.
const DANCING: u8 = 16;

async fn world() -> (Instance, TestClient, i32) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
                  game-mode = \"survival\"\ngenerator = \"test:flat\"\n\
                  physics = \"vanilla:physics\"\nmobs = \"test:herd\"\nspawn = [0.5, 63.0, 0.5]\n";
    let instance = plugins::start(&dir, config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    scene::summon(&instance, "allay", [1.5, 63.0, 0.5], "");
    let seen = until(&mut ann, |got| !allays(got).is_empty()).await;
    let allay = allays(&seen)[0];
    (instance, ann, allay)
}

/// Reads on until `done` holds, and fails if it never does.
async fn until(client: &mut TestClient, done: impl Fn(&[Other]) -> bool) -> Vec<Other> {
    let seen = others_until(client, &done).await;
    assert!(done(&seen), "{seen:#?}");
    seen
}

/// The IDs of the allays that appeared.
fn allays(seen: &[Other]) -> Vec<i32> {
    let wanted = entity_kind("allay");
    seen.iter()
        .filter_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
        .collect()
}

/// The places that `seen` says the entity came to.
fn places(seen: &[Other], entity: i32) -> impl Iterator<Item = (f64, f64, f64)> + '_ {
    seen.iter().filter_map(move |o| match o {
        Other::Moved { id, position, .. } if *id == entity => Some(*position),
        _ => None,
    })
}

/// Whether the entity came to `x`, give or take a block: what Ann drops slides a little.
fn came_along(seen: &[Other], entity: i32, x: f64) -> bool {
    places(seen, entity).any(|p| (p.0 - x).abs() < 1.0)
}

/// Whether the two places are the same.
fn came_on(place: (f64, f64, f64), at: (f64, f64, f64)) -> bool {
    (place.0 - at.0).abs() < 0.3 && (place.1 - at.1).abs() < 0.3 && (place.2 - at.2).abs() < 0.3
}

/// Whether `seen` says last that the entity dances.
fn dances(seen: &[Other], entity: i32) -> Option<bool> {
    seen.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == entity => values.iter().find_map(|v| match v {
            (DANCING, EntityDataValue::Boolean { value }) => Some(*value),
            _ => None,
        }),
        _ => None,
    })
}

/// Gives Ann one of the item and has them click the allay with it. Returns what a client sees
/// until the allay holds it.
async fn hand_over(
    instance: &Instance,
    ann: &mut TestClient,
    allay: i32,
    name: &str,
) -> Vec<Other> {
    scene::stack(instance, "Ann", name);
    window(ann, |s| holds(s, name, 1)).await;
    ann.use_entity(allay, InteractionHand::MainHand)
        .await
        .unwrap();
    let held = Some(Some(item(name)));
    until(ann, |got| worn(got, allay, MAIN_HAND) == held).await
}

/// Has Ann drop one of the item at `x`, and then stand far off.
async fn drop_at(instance: &Instance, ann: &mut TestClient, name: &str, x: f64) {
    scene::teleport(instance, "Ann", [x, 63.0, 0.5]);
    scene::stack(instance, "Ann", name);
    window(ann, |s| holds(s, name, 1)).await;
    // Down, so that it stays where Ann stands.
    ann.look(0.0, 90.0).await.unwrap();
    dig(ann, PlayerActionKind::DropItem, [0, 0, 0], 1).await;
    until(ann, |got| dropped(got).contains(&item(name))).await;
    scene::teleport(instance, "Ann", [0.5, 63.0, 8.5]);
}

#[tokio::test]
async fn an_allay_holds_what_it_is_handed_and_gives_it_back() {
    let (instance, mut ann, allay) = world().await;
    hand_over(&instance, &mut ann, allay, "emerald").await;
    ann.use_entity(allay, InteractionHand::MainHand)
        .await
        .unwrap();
    window(&mut ann, |s| holds(s, "emerald", 1)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_allay_goes_to_more_of_what_it_holds() {
    let (instance, mut ann, allay) = world().await;
    hand_over(&instance, &mut ann, allay, "emerald").await;
    // The diamond is nearer.
    drop_at(&instance, &mut ann, "diamond", 4.5).await;
    drop_at(&instance, &mut ann, "emerald", 7.5).await;
    let seen = until(&mut ann, |got| came_along(got, allay, 7.5)).await;
    assert!(!came_along(&seen, allay, 4.5), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_allay_hears_a_note_block() {
    let (instance, mut ann, allay) = world().await;
    scene::block(&instance, [4, 63, 4], "note_block");
    scene::block(&instance, [5, 63, 4], "redstone_block");
    // The top of the note block.
    until(&mut ann, |got| {
        places(got, allay).any(|p| came_on(p, (4.5, 64.0, 4.5)))
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_allay_dances_while_a_jukebox_plays() {
    let (instance, mut ann, allay) = world().await;
    scene::block(&instance, [2, 63, 2], "jukebox");
    scene::give(&instance, "Ann", "music_disc_11", 1);
    window(&mut ann, |s| holds(s, "music_disc_11", 1)).await;
    ann.use_item_on([2, 63, 2], BlockFace::Up, 1).await.unwrap();
    until(&mut ann, |got| dances(got, allay) == Some(true)).await;
    scene::block(&instance, [2, 63, 2], "air");
    until(&mut ann, |got| dances(got, allay) == Some(false)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_allay_makes_another_and_then_rests() {
    let (instance, mut ann, allay) = world().await;
    scene::give(&instance, "Ann", "amethyst_shard", 2);
    window(&mut ann, |s| holds(s, "amethyst_shard", 2)).await;
    ann.use_entity(allay, InteractionHand::MainHand)
        .await
        .unwrap();
    until(&mut ann, |got| !allays(got).is_empty()).await;
    // It rests, so its mind takes the second shard as any item and makes no third.
    ann.use_entity(allay, InteractionHand::MainHand)
        .await
        .unwrap();
    let shard = Some(Some(item("amethyst_shard")));
    let seen = until(&mut ann, |got| worn(got, allay, MAIN_HAND) == shard).await;
    assert_eq!(allays(&seen), [0; 0], "{seen:#?}");
    let third = |o: &Other| !allays(std::slice::from_ref(o)).is_empty();
    no_others_for(&mut ann, 1_000, third).await;
    // Both shards are gone, so the stick goes into the hand.
    scene::give(&instance, "Ann", "stick", 1);
    window(&mut ann, |s| holds(s, "stick", 1)).await;
    instance.shutdown().await;
}
