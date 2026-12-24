//! Respawning at beds and respawn anchors, as a client sees it (issue #257).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;
use common::beds::{
    HEAD, bed, die_and_respawn, killer, said, stand, target, teleported, walk_to_ann,
};
use common::building::{start, world};
use common::worlds::seen;
use orewyn::tools::testclient::Fought;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

#[tokio::test]
async fn a_player_respawns_at_its_bed_and_at_the_world_spawn_once_the_bed_is_gone() {
    let instance = start(&world("survival", 8.5, None), "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    bed(&instance, "red_bed");
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    seen(&mut bob, 500).await;
    walk_to_ann(&mut bob).await;

    let got = die_and_respawn(&mut ann, &mut bob, id).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no bed respawn: {got:?}"));
    assert!((at.0 - 2.0).abs() <= 2.0 && at.2.abs() <= 2.0, "{at:?}");

    instance.command("setblock 2 63 0 air");
    walk_to_ann(&mut bob).await;
    ann.move_to(7.0, 63.0, 0.5).await.unwrap();
    let id = target(&mut ann).await.unwrap_or(id);
    let got = die_and_respawn(&mut ann, &mut bob, id).await;
    assert!(said(&got, "block.minecraft.spawn.not_valid"), "{got:?}");
    assert_eq!(teleported(&got), None, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_charged_anchor_sets_the_spawn_point_in_the_nether_and_spends_a_charge() {
    let config = "[worlds]\nview-distance = 2\ndefault = \"orewyn:world\"\n\
         [worlds.\"orewyn:world\"]\ntype = \"minecraft:the_nether\"\ngame-mode = \"survival\"\n\
         generator = \"test:flat\"\nspawn = [8.5, 63.0, 0.5]\n";
    let instance = start(config, "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    instance.command("setblock 2 63 0 respawn_anchor");
    instance.command("give Bob glowstone 2");
    seen(&mut bob, 300).await;
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    bob.use_item_on(HEAD, BlockFace::Up, 2).await.unwrap();
    seen(&mut bob, 500).await;
    bob.select_slot(1).await.unwrap();
    bob.use_item_on(HEAD, BlockFace::Up, 3).await.unwrap();
    let got = seen(&mut bob, 500).await;
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    let charges = |n: u8| common::building::state_of(&format!("respawn_anchor[charges={n}]"));
    assert_eq!(bob.block_at(2, 63, 0), charges(2));

    walk_to_ann(&mut bob).await;
    let got = die_and_respawn(&mut ann, &mut bob, id).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no anchor respawn: {got:?}"));
    assert!(
        (at.0 - 2.5).abs() <= 1.0 && (at.2 - 0.5).abs() <= 1.0,
        "{at:?}"
    );
    assert_eq!(bob.block_at(2, 63, 0), charges(1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bed_in_the_nether_explodes_and_hurts() {
    let config = "[worlds]\nview-distance = 2\ndefault = \"orewyn:world\"\n\
         [worlds.\"orewyn:world\"]\ntype = \"minecraft:the_nether\"\ngame-mode = \"survival\"\n\
         generator = \"test:flat\"\nspawn = [8.5, 63.0, 0.5]\n";
    let instance = start(config, "stone").await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    bed(&instance, "red_bed");
    seen(&mut bob, 300).await;
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let got = bob.fought_for(Duration::from_millis(800)).await.unwrap();
    let hurt = got
        .iter()
        .any(|f| matches!(f, Fought::Health(h) if *h < 20.0));
    assert!(hurt, "{got:?}");
    assert_eq!(bob.block_at(2, 63, 0), common::building::state_of("air"));
    instance.shutdown().await;
}

#[tokio::test]
async fn the_respawn_point_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = world("survival", 8.5, Some(&path));
    let instance = start(&config, "stone").await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    bed(&instance, "red_bed");
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    seen(&mut bob, 500).await;
    walk_to_ann(&mut bob).await;
    seen(&mut bob, 200).await;
    drop(bob);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    walk_to_ann(&mut bob).await;
    let got = die_and_respawn(&mut ann, &mut bob, id).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no bed respawn: {got:?}"));
    assert!((at.0 - 2.0).abs() <= 2.0 && at.2.abs() <= 2.0, "{at:?}");
    instance.shutdown().await;
}
