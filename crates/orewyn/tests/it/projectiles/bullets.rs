//! Arrows and blasts take a shulker bullet down (issue #3631).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn::wire::{Nbt, NbtCompound};
use uuid::Uuid;

use crate::bows::shoot;
use crate::common::building::{HOTBAR, joined, until_holds};
use crate::common::clock;
use crate::common::scene;
use crate::common::worlds::seen;
use crate::saved_entities::{appeared, comes_back, config, create, doubles, uuid_tag, write};

const BULLET: Uuid = Uuid::from_u128(1);
const PIG: Uuid = Uuid::from_u128(2);

fn thing(kind: &str, uuid: Uuid, at: [f64; 3]) -> NbtCompound {
    NbtCompound::new()
        .with("id", Nbt::String(format!("minecraft:{kind}")))
        .with("UUID", uuid_tag(uuid))
        .with("Pos", doubles(at))
        .with("Motion", doubles([0.0, 0.0, 0.0]))
}

/// Ann beside a bullet that hangs in the air east of her, as one does that has a target and
/// no way towards it yet. Gives her ID of the bullet.
async fn hanging() -> (tempfile::TempDir, Instance, TestClient, i32) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    create(&config).await;
    let target = uuid_tag(PIG);
    let bullet = thing("shulker_bullet", BULLET, [4.5, 64.35, 0.5]).with("Target", target);
    write(&path, &[bullet, thing("pig", PIG, [9.5, 63.0, 0.5])]);

    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let back = comes_back(&instance, &mut ann, "Ann").await;
    let (id, ..) = appeared(&back, BULLET).expect("the bullet is shown");
    (dir, instance, ann, id)
}

/// Waits until the client hears the bullet being destroyed.
async fn taken_down(client: &mut TestClient) {
    let hurt = |s: &Seen| matches!(s, Seen::PlayedSound { name, .. } if name.ends_with("entity.shulker_bullet.hurt"));
    let deadline = clock::now() + Duration::from_secs(30);
    let mut got = Vec::new();
    while !got.iter().any(hurt) {
        assert!(clock::now() < deadline, "{got:#?}");
        got.extend(seen(client, 100).await);
    }
}

#[tokio::test]
async fn an_arrow_takes_it_down() {
    let (_dir, instance, mut ann, _) = hanging().await;
    scene::teleport(&instance, "Ann", [0.5, 63.0, 0.5]);
    scene::give(&instance, "Ann", "bow", 1);
    until_holds(&mut ann, HOTBAR, "bow").await;

    // East and level, drawn to the end.
    shoot(&mut ann, (-90.0, 0.0), 1_100).await;

    taken_down(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_blast_takes_it_down() {
    let (_dir, instance, mut ann, _) = hanging().await;

    let tnt = ([4, 63, 2], "tnt");
    scene::blocks(&instance, [tnt, ([4, 63, 3], "redstone_block")]);

    taken_down(&mut ann).await;
    instance.shutdown().await;
}
