//! The bobber on armour stands, item frames, primed TNT, falling blocks and leash knots
//! (issue #3082).

use crate::common::clock::InGame;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Other, TestClient};
use orewyn::wire::{Nbt, NbtCompound};
use tempfile::TempDir;

use super::edges::{hangs_on, path, spawn_of};
use super::{HAND, LURE, bobber, pool, removed, use_rod};
use crate::common::building::{HOTBAR, item, joined, with_mobs, world};
use crate::common::inventory::Player;
use crate::common::worlds::{entity_kind, others_until};
use crate::enchanted_tools::{ann, equip};
use crate::saved_entities::{comes_back, config, create, doubles, write};

/// Casts with `look`, and returns the bobber once it hangs on `entity`.
pub(super) async fn cast_at(
    ann: &mut Player,
    bob: &mut TestClient,
    look: (f32, f32),
    entity: i32,
) -> i32 {
    use_rod(ann, look, 1).await;
    let got = others_until(bob, |o| hangs_on(o, entity)).await;
    assert!(hangs_on(&got, entity), "{got:?}");
    bobber(&got).unwrap().0
}

/// Reels in and returns what `bob` saw until `done`.
pub(super) async fn reel(
    ann: &mut Player,
    bob: &mut TestClient,
    look: (f32, f32),
    done: impl Fn(&[Other]) -> bool,
) -> Vec<Other> {
    use_rod(ann, look, 2).await;
    let got = others_until(bob, &done).await;
    assert!(done(&got), "{got:?}");
    got
}

/// Whether the entity was told to be west of x 4.3, towards Ann.
fn pulled(seen: &[Other], entity: i32) -> bool {
    path(seen, entity).iter().any(|p| p.0 < 4.3)
}

#[tokio::test]
async fn a_bobber_hangs_on_an_armour_stand_and_leaves_it() {
    let (instance, mut ann, mut bob) = pool().await;
    instance.command("setblock 4 62 0 stone");
    instance.command("gamemode creative Bob");
    bob.move_to(4.5, 63.0, 3.5).await.unwrap();
    bob.set_creative_slot(HOTBAR, item("armor_stand"))
        .await
        .unwrap();
    bob.use_item_on([4, 62, 0], BlockFace::Up, 1).await.unwrap();
    let stand = spawn_of(&mut bob, "armor_stand").await;

    let id = cast_at(&mut ann, &mut bob, (-90.0, 0.0), stand).await;
    let got = reel(&mut ann, &mut bob, (-90.0, 0.0), |o| removed(o, id)).await;
    assert!(!removed(&got, stand), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bobber_hangs_on_an_item_frame_and_leaves_it() {
    let (instance, mut ann, mut bob) = pool().await;
    instance.command("setblock 5 64 0 stone");
    instance.command("gamemode creative Bob");
    bob.move_to(4.5, 63.0, 3.5).await.unwrap();
    bob.set_creative_slot(HOTBAR, item("item_frame"))
        .await
        .unwrap();
    bob.use_item_on([5, 64, 0], BlockFace::West, 1)
        .await
        .unwrap();
    let frame = spawn_of(&mut bob, "item_frame").await;

    let id = cast_at(&mut ann, &mut bob, (-90.0, 0.0), frame).await;
    let got = reel(&mut ann, &mut bob, (-90.0, 0.0), |o| removed(o, id)).await;
    assert!(!removed(&got, frame), "{got:?}");
    instance.shutdown().await;
}

/// A world saved with `entity`, which is of the kind `name`, joined by Ann with a rod and
/// Bob who watches, and the entity's ID.
async fn saved_with(
    entity: NbtCompound,
    name: &str,
) -> (TempDir, Instance, Player, TestClient, i32) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    create(&config).await;
    write(&path, &[entity]);

    let instance = scene::start(&config, "stone").await;
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    // What a chunk holds as a client joins it is told before the join ends.
    let back = comes_back(&instance, &mut bob, "Bob").await;
    let kind = entity_kind(name);
    let id = back.iter().find_map(|o| match o {
        Other::Spawned { id, kind: k, .. } if *k == kind => Some(*id),
        _ => None,
    });
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(0.5, 63.0, 6.5).await.unwrap();
    equip(&instance, &mut ann, HAND, "fishing_rod", LURE, 0).await;
    bob.others_in(Duration::from_millis(300)).await.unwrap();
    (dir, instance, ann, bob, id.unwrap())
}

#[tokio::test]
async fn a_bobber_hangs_on_primed_tnt_and_pulls_it() {
    // A fuse that no runner is slow enough to outlast.
    let primed = NbtCompound::new()
        .with("id", Nbt::String("minecraft:tnt".into()))
        .with("Pos", doubles([4.5, 63.0, 0.5]))
        .with("fuse", Nbt::Short(30_000));
    let (_dir, instance, mut ann, mut bob, tnt) = saved_with(primed, "tnt").await;

    let id = cast_at(&mut ann, &mut bob, (-90.0, 15.0), tnt).await;
    reel(&mut ann, &mut bob, (-90.0, 15.0), |o| {
        removed(o, id) && pulled(o, tnt)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bobber_hangs_on_a_falling_block_and_pulls_it() {
    let sand = NbtCompound::new().with("Name", Nbt::String("minecraft:sand".into()));
    // Without gravity it stays in the air to be met.
    let block = NbtCompound::new()
        .with("id", Nbt::String("minecraft:falling_block".into()))
        .with("Pos", doubles([4.5, 64.0, 0.5]))
        .with("NoGravity", Nbt::Byte(1))
        .with("BlockState", Nbt::Compound(sand));
    let (_dir, instance, mut ann, mut bob, sand) = saved_with(block, "falling_block").await;
    // Ann stands above it, so the pull lifts it and it does not land at once.
    instance.command("setblock 0 65 0 stone");
    instance.command("tp Ann 0.5 66 0.5");

    let id = cast_at(&mut ann, &mut bob, (-90.0, 35.0), sand).await;
    reel(&mut ann, &mut bob, (-90.0, 35.0), |o| {
        removed(o, id) && pulled(o, sand)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bobber_hangs_on_a_leash_knot() {
    let config = with_mobs(&world("survival", 0.5, None));
    let instance = scene::start(&config, "stone").await;
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 2.5).await.unwrap();
    bob.move_to(0.5, 63.0, 6.5).await.unwrap();
    instance.command("setblock 2 63 2 oak_fence");
    instance.command("gamemode creative Bob");
    // The cow stands behind the fence, out of the way of the line.
    instance.command("summon cow 3.5 63 2.5 {NoAI:1b}");
    let cow = spawn_of(&mut bob, "cow").await;
    bob.set_creative_slot(HOTBAR, item("lead")).await.unwrap();
    bob.move_to(2.5, 63.0, 4.5).await.unwrap();
    bob.use_entity(cow, InteractionHand::MainHand)
        .await
        .unwrap();
    bob.use_item_on([2, 63, 2], BlockFace::Up, 1).await.unwrap();
    let knot = spawn_of(&mut bob, "leash_knot").await;
    equip(&instance, &mut ann, HAND, "fishing_rod", LURE, 0).await;
    bob.others_in(Duration::from_millis(300)).await.unwrap();

    let id = cast_at(&mut ann, &mut bob, (-90.0, 24.0), knot).await;
    let got = reel(&mut ann, &mut bob, (-90.0, 24.0), |o| removed(o, id)).await;
    assert!(!removed(&got, knot), "{got:?}");
    instance.shutdown().await;
}
