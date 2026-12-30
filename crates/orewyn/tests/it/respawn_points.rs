//! Respawning at beds and respawn anchors, as a client sees it (issue #257).

use std::time::Duration;

use crate::common;
use crate::death::respawned;
use common::beds::{
    HEAD, bed, die_and_respawn, died, kill, killer, said, sets_spawn, stand, target, teleported,
    walk_to_ann,
};
use common::building::{item, passes, start, state_of, world};
use common::craters;
use common::status::online;
use common::worlds::{fought_until, join, nothing_for, seen, seen_until, watch};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Fought, Other, Seen, TestClient};
use tokio::time::Instant;

fn heard(got: &[Seen], what: &str) -> bool {
    let name = format!("minecraft:block.respawn_anchor.{what}");
    got.iter()
        .any(|s| matches!(s, Seen::PlayedSound { name: n, .. } if *n == name))
}

const RED_BED: &str = "red_bed[facing=east,part=head]";

#[tokio::test]
async fn a_player_respawns_at_its_bed_and_at_the_world_spawn_once_the_bed_is_gone() {
    let instance = start(&world("survival", 8.5, None), "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    bed(&instance, "red_bed");
    passes(&mut bob, HEAD, RED_BED).await;
    sets_spawn(&mut bob).await;
    walk_to_ann(&mut bob).await;

    let at_bed = |got: &[Seen]| teleported(got).is_some();
    let got = die_and_respawn(&mut ann, &mut bob, id, at_bed).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no bed respawn: {got:?}"));
    assert!((at.0 - 2.0).abs() <= 2.0 && at.2.abs() <= 2.0, "{at:?}");

    instance.command("setblock 2 63 0 air");
    walk_to_ann(&mut bob).await;
    ann.move_to(7.0, 63.0, 0.5).await.unwrap();
    let id = target(&mut ann).await.unwrap_or(id);
    let gone = |got: &[Seen]| said(got, "block.minecraft.spawn.not_valid");
    let got = die_and_respawn(&mut ann, &mut bob, id, gone).await;
    assert!(said(&got, "block.minecraft.spawn.not_valid"), "{got:?}");
    assert_eq!(teleported(&got), None, "{got:?}");
    nothing_for(&mut bob, 500, |s| matches!(s, Seen::Teleport { .. })).await;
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
    let glowstone = item("glowstone");
    let given = |got: &[Seen]| {
        got.iter()
            .any(|s| matches!(s, Seen::Screen(s) if s.total(glowstone) == 2))
    };
    seen_until(&mut bob, |_, got| given(got)).await;
    passes(&mut bob, HEAD, "respawn_anchor").await;
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    bob.use_item_on(HEAD, BlockFace::Up, 2).await.unwrap();
    bob.select_slot(1).await.unwrap();
    bob.use_item_on(HEAD, BlockFace::Up, 3).await.unwrap();
    let set = |got: &[Seen]| {
        said(got, "block.minecraft.set_spawn") && heard(got, "charge") && heard(got, "set_spawn")
    };
    let got = seen_until(&mut bob, |_, got| set(got)).await;
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    let charges = |n: u8| state_of(&format!("respawn_anchor[charges={n}]"));
    passes(&mut bob, HEAD, "respawn_anchor[charges=2]").await;
    assert_eq!(bob.block_at(2, 63, 0), charges(2));
    assert!(heard(&got, "charge") && heard(&got, "set_spawn"), "{got:?}");

    walk_to_ann(&mut bob).await;
    let spent = |got: &[Seen]| teleported(got).is_some() && heard(got, "deplete");
    let got = die_and_respawn(&mut ann, &mut bob, id, spent).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no anchor respawn: {got:?}"));
    assert!(
        (at.0 - 2.5).abs() <= 1.0 && (at.2 - 0.5).abs() <= 1.0,
        "{at:?}"
    );
    passes(&mut bob, HEAD, "respawn_anchor[charges=1]").await;
    assert_eq!(bob.block_at(2, 63, 0), charges(1));
    assert!(heard(&got, "deplete"), "{got:?}");
    instance.shutdown().await;
}

/// A survival world of the Nether, where a bed explodes.
const NETHER: &str = "[worlds]\nview-distance = 2\ndefault = \"orewyn:world\"\n\
     [worlds.\"orewyn:world\"]\ntype = \"minecraft:the_nether\"\ngame-mode = \"survival\"\n\
     generator = \"test:flat\"\nspawn = [8.5, 63.0, 0.5]\n";

/// What Bob sees of others as his bed explodes: it has gone, and all that the tick of the
/// blast dropped is there.
async fn blast(instance: &Instance, bob: &mut TestClient) -> Vec<Other> {
    let deadline = Instant::now() + common::movement::PATIENCE;
    let mut got = Vec::new();
    while bob.block_at(2, 63, 0) == state_of(RED_BED) && Instant::now() < deadline {
        got.extend(bob.others_for(Duration::from_millis(100)).await.unwrap());
    }
    got.extend(watch(instance, bob, |_| true).await);
    got
}

#[tokio::test]
async fn the_block_decay_rule_decides_whether_a_beds_blast_loses_loot() {
    for decay in [false, true] {
        let instance = start(NETHER, "stone").await;
        instance.command(&format!("gamerule block_explosion_drop_decay {decay}"));
        let mut bob = stand(&instance, "Bob", 0.5).await;
        craters::cleared(&instance, &mut bob).await;
        bed(&instance, "red_bed");
        passes(&mut bob, HEAD, RED_BED).await;
        let before = craters::ground_around(&bob, [2, 0], "stone");
        bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
        let got = blast(&instance, &mut bob).await;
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
    passes(&mut bob, HEAD, RED_BED).await;
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let died = "death.attack.badRespawnPoint.message\
                (Bob,chat.square_brackets(death.attack.badRespawnPoint.link()))";
    let died = Fought::Died(died.to_owned());
    let got = fought_until(&mut bob, |got| got.contains(&died)).await;
    assert!(got.contains(&died), "{got:?}");
    // The blocks of the blast come before what is said after it.
    instance.command("tellraw Bob {translate:\"test.done\"}");
    let done = Fought::Translated("test.done()".to_owned());
    let told = fought_until(&mut bob, |got| got.contains(&done)).await;
    assert!(told.contains(&done), "{told:?}");
    assert_ne!(bob.block_at(2, 63, 0), state_of(RED_BED));
    // A third of the places over solid ground burn, so some do in a radius of five.
    let fire = state_of("fire");
    let burns = (-3..8).any(|x| (-5..6).any(|z| bob.block_at(x, 63, z) == fire));
    assert!(burns, "no fire around the bed");
    instance.shutdown().await;
}

/// Kills Bob, whose point `block` sets, and lets him leave from the death screen.
async fn dies_and_leaves(instance: &Instance, block: &str) -> TestClient {
    let mut ann = killer(instance).await;
    let mut bob = stand(instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    let placed = if block.ends_with("_bed") {
        bed(instance, block);
        format!("{block}[facing=east,part=head]")
    } else {
        instance.command(&format!("setblock 2 63 0 {block}"));
        block.to_owned()
    };
    passes(&mut bob, HEAD, &placed).await;
    sets_spawn(&mut bob).await;
    walk_to_ann(&mut bob).await;
    let got = kill(&mut ann, &mut bob, id, died).await;
    assert!(died(&got), "{got:?}");
    drop(bob);
    online(instance, 1).await;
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
    let told =
        |got: &[Seen]| said(got, "block.minecraft.spawn.not_valid") && respawned(got).is_some();
    let got = seen_until(&mut bob, |_, got| told(got)).await;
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
    let got = seen_until(&mut bob, |_, got| heard(got, "deplete")).await;
    assert!(heard(&got, "deplete"), "{got:?}");
    passes(&mut bob, HEAD, "respawn_anchor[charges=1]").await;
    let charges = state_of("respawn_anchor[charges=1]");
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
    passes(&mut bob, HEAD, RED_BED).await;
    sets_spawn(&mut bob).await;
    walk_to_ann(&mut bob).await;
    seen(&mut bob, 200).await;
    drop(bob);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    walk_to_ann(&mut bob).await;
    let at_bed = |got: &[Seen]| teleported(got).is_some();
    let got = die_and_respawn(&mut ann, &mut bob, id, at_bed).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no bed respawn: {got:?}"));
    assert!((at.0 - 2.0).abs() <= 2.0 && at.2.abs() <= 2.0, "{at:?}");
    instance.shutdown().await;
}
