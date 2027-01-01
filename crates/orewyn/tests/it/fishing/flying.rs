//! The bobber on fireballs, wind charges and shulker bullets (issue #3098).

use crate::common::scene;
use orewyn::kernel::EntityOp;
use orewyn::wire::{Nbt, NbtCompound};
use uuid::Uuid;

use super::edges::spawn_of;
use super::scenery::{cast_at, reel};
use super::{HAND, LURE, pool, removed};
use crate::common::building::joined;
use crate::common::clock::InGame;
use crate::enchanted_tools::{ann, equip};
use crate::saved_entities::{appeared, comes_back, config, create, doubles, uuid_tag, write};

/// Looks east and level.
const LEVEL: (f32, f32) = (-90.0, 0.0);

/// The bobber flies past an arrow and a small fireball and hangs on `kind` behind them.
async fn hangs_behind_what_it_passes(kind: &str) {
    let (instance, mut ann, mut bob) = pool().await;
    let things = [("arrow", 1.8), ("small_fireball", 2.6), (kind, 3.8)];
    for (number, (name, x)) in (1..).zip(things) {
        instance.entity(EntityOp::Spawn {
            world: "orewyn:world".into(),
            uuid: Uuid::from_u128(number),
            kind: name.into(),
            data: 0,
            position: [x, 64.2, 0.5],
        });
    }
    let target = spawn_of(&mut bob, kind).await;
    let id = cast_at(&mut ann, &mut bob, LEVEL, target).await;
    let got = reel(&mut ann, &mut bob, LEVEL, |o| removed(o, id)).await;
    assert!(!removed(&got, target), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bobber_hangs_on_a_fireball() {
    hangs_behind_what_it_passes("fireball").await;
}

#[tokio::test]
async fn a_bobber_hangs_on_a_wind_charge() {
    hangs_behind_what_it_passes("wind_charge").await;
}

#[tokio::test]
async fn a_bobber_hangs_on_a_breeze_wind_charge() {
    hangs_behind_what_it_passes("breeze_wind_charge").await;
}

#[tokio::test]
async fn a_bobber_hangs_on_a_shulker_bullet() {
    hangs_behind_what_it_passes("shulker_bullet").await;
}

#[tokio::test]
async fn reeling_in_pulls_a_wind_charge_in_flight() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    create(&config).await;
    // Without motion it stays in the air to be met.
    let charge = NbtCompound::new()
        .with("id", Nbt::String("minecraft:wind_charge".into()))
        .with("UUID", uuid_tag(Uuid::from_u128(1)))
        .with("Pos", doubles([4.5, 63.2, 0.5]))
        .with("Motion", doubles([0.0, 0.0, 0.0]));
    write(&path, &[charge]);

    let instance = scene::start(&config, "stone").await;
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    let back = comes_back(&instance, &mut bob, "Bob").await;
    let (charge, ..) = appeared(&back, Uuid::from_u128(1)).unwrap();
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(0.5, 63.0, 6.5).await.unwrap();
    equip(&instance, &mut ann, HAND, "fishing_rod", LURE, 0).await;
    bob.others_in(std::time::Duration::from_millis(300))
        .await
        .unwrap();

    let look = (-90.0, 15.0);
    let id = cast_at(&mut ann, &mut bob, look, charge).await;
    reel(&mut ann, &mut bob, look, |o| {
        // Pulled towards Ann, it flies until it bursts on what it meets.
        removed(o, id) && removed(o, charge)
    })
    .await;
    instance.shutdown().await;
}
