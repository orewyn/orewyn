//! Respawning at beds and respawn anchors, as a client sees it (issue #257).

use crate::common::clock::InGame;
use std::time::Duration;

use crate::common;
use crate::death::respawned;
use common::beds::{
    HEAD, bed, die_and_respawn, killer, said, stand, target, teleported, walk_to_ann,
};
use common::building::{start, world};
use common::craters;
use common::worlds::{join, seen};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Fought, Seen, TestClient};

fn heard(got: &[Seen], what: &str) -> bool {
    let name = format!("minecraft:block.respawn_anchor.{what}");
    got.iter()
        .any(|s| matches!(s, Seen::PlayedSound { name: n, .. } if *n == name))
}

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
    let instance = start(NETHER, "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    instance.command("setblock 2 63 0 respawn_anchor");
    instance.command("give Bob glowstone 2");
    seen(&mut bob, 300).await;
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    bob.use_item_on(HEAD, BlockFace::Up, 2).await.unwrap();
    let mut got = seen(&mut bob, 500).await;
    bob.select_slot(1).await.unwrap();
    bob.use_item_on(HEAD, BlockFace::Up, 3).await.unwrap();
    got.extend(seen(&mut bob, 500).await);
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    let charges = |n: u8| common::building::state_of(&format!("respawn_anchor[charges={n}]"));
    assert_eq!(bob.block_at(2, 63, 0), charges(2));
    assert!(heard(&got, "charge") && heard(&got, "set_spawn"), "{got:?}");

    walk_to_ann(&mut bob).await;
    let got = die_and_respawn(&mut ann, &mut bob, id).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no anchor respawn: {got:?}"));
    assert!(
        (at.0 - 2.5).abs() <= 1.0 && (at.2 - 0.5).abs() <= 1.0,
        "{at:?}"
    );
    assert_eq!(bob.block_at(2, 63, 0), charges(1));
    assert!(heard(&got, "deplete"), "{got:?}");
    instance.shutdown().await;
}

/// A survival world of the Nether, where a bed explodes.
const NETHER: &str = "[worlds]\nview-distance = 2\ndefault = \"orewyn:world\"\n\
     [worlds.\"orewyn:world\"]\ntype = \"minecraft:the_nether\"\ngame-mode = \"survival\"\n\
     generator = \"test:flat\"\nspawn = [8.5, 63.0, 0.5]\n";

#[tokio::test]
async fn the_block_decay_rule_decides_whether_a_beds_blast_loses_loot() {
    for decay in [false, true] {
        let instance = start(NETHER, "stone").await;
        instance.command(&format!("gamerule block_explosion_drop_decay {decay}"));
        let mut bob = stand(&instance, "Bob", 0.5).await;
        instance.command("fill -3 63 -5 7 64 5 air");
        bed(&instance, "red_bed");
        seen(&mut bob, 300).await;
        let before = craters::ground_around(&bob, [2, 0], "stone");
        bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
        let got = bob.others_in(Duration::from_secs(2)).await.unwrap();
        let taken = before - craters::ground_around(&bob, [2, 0], "stone");
        craters::assert_loot(&got, taken, "cobblestone", decay);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_bed_in_the_nether_explodes_sets_fire_and_kills_by_design() {
    let instance = start(NETHER, "stone").await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    // The floor of this world is the bed's level: make room above the stone below.
    instance.command("fill -3 63 -5 7 64 5 air");
    bed(&instance, "red_bed");
    seen(&mut bob, 300).await;
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let got = bob.fought_in(Duration::from_millis(800)).await.unwrap();
    let died = "death.attack.badRespawnPoint.message\
                (Bob,chat.square_brackets(death.attack.badRespawnPoint.link()))";
    assert!(got.contains(&Fought::Died(died.to_owned())), "{got:?}");
    assert_ne!(
        bob.block_at(2, 63, 0),
        common::building::state_of("red_bed")
    );
    // A third of the places over solid ground burn, so some do in a radius of five.
    let fire = common::building::state_of("fire");
    let burns = (-3..8).any(|x| (-5..6).any(|z| bob.block_at(x, 63, z) == fire));
    assert!(burns, "no fire around the bed");
    instance.shutdown().await;
}

/// Kills Bob, whose point `block` sets, and lets him leave from the death screen.
async fn dies_and_leaves(instance: &Instance, block: &str) -> TestClient {
    let mut ann = killer(instance).await;
    let mut bob = stand(instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    if block.ends_with("_bed") {
        bed(instance, block);
    } else {
        instance.command(&format!("setblock 2 63 0 {block}"));
    }
    seen(&mut bob, 300).await;
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    seen(&mut bob, 500).await;
    walk_to_ann(&mut bob).await;
    for _ in 0..4 {
        ann.attack(id).await.unwrap();
        bob.fought_in(Duration::from_millis(800)).await.unwrap();
    }
    drop(bob);
    ann.others_in(Duration::from_millis(500)).await.unwrap();
    ann
}

#[tokio::test]
async fn a_player_who_left_dead_is_told_at_its_join_that_its_bed_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 8.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let _ann = dies_and_leaves(&instance, "red_bed").await;
    instance.command("setblock 2 63 0 air");

    let (mut bob, _) = join(&instance, "Bob").await;
    let got = seen(&mut bob, 3_000).await;
    assert!(said(&got, "block.minecraft.spawn.not_valid"), "{got:?}");
    assert_eq!(respawned(&got), Some((8.5, 63.0, 0.5)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_left_dead_spends_a_charge_of_its_anchor_at_its_join() {
    let dir = tempfile::tempdir().unwrap();
    let config = format!(
        "[worlds]\nview-distance = 2\ndefault = \"orewyn:world\"\n\
         [worlds.\"orewyn:world\"]\ntype = \"minecraft:the_nether\"\ngame-mode = \"survival\"\n\
         generator = \"test:flat\"\nspawn = [8.5, 63.0, 0.5]\n\
         storage = \"vanilla:anvil\"\npath = {:?}\n",
        dir.path().join("world").display()
    );
    let instance = start(&config, "stone").await;
    let _ann = dies_and_leaves(&instance, "respawn_anchor[charges=2]").await;

    let (mut bob, _) = join(&instance, "Bob").await;
    let got = seen(&mut bob, 3_000).await;
    assert!(heard(&got, "deplete"), "{got:?}");
    let charges = common::building::state_of("respawn_anchor[charges=1]");
    assert_eq!(bob.block_at(2, 63, 0), charges);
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
