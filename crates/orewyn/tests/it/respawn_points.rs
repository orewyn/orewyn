//! Respawning at beds and respawn anchors, as a client sees it (issue #257).

use crate::common;
use crate::common::scene;
use crate::death::respawned;

mod blast;
use common::beds::{
    HEAD, bed, die_and_respawn, died, kill, killer, said, sets_spawn, stand, target, teleported,
    walk_to_ann,
};
use common::building::{item, passes, start_plugins, state_of, world};
use common::plugins;
use common::status::online;
use common::worlds::{join, nothing_for, seen, seen_until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;
use orewyn::tools::testclient::{Seen, TestClient};

fn heard(got: &[Seen], what: &str) -> bool {
    let name = format!("minecraft:block.respawn_anchor.{what}");
    got.iter()
        .any(|s| matches!(s, Seen::PlayedSound { name: n, .. } if *n == name))
}

const RED_BED: &str = "red_bed[facing=east,part=head]";
/// A charged anchor, which explodes outside the Nether.
const ANCHOR: &str = "respawn_anchor[charges=1]";

/// A world with the plugin `test:napper`, which sets respawn points.
async fn start_napper(extra: &str) -> (Instance, plugins::Dir) {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_napper");
    // The folder lasts as long as the instance: without its package the plugin goes.
    (start_plugins(&scene::add(dir.clone()), extra).await, dir)
}

/// A plugin makes the bed at [`HEAD`] Bob's respawn point.
async fn takes_the_bed(bob: &mut TestClient) {
    bob.command("nap mine").await.unwrap();
    seen_until(bob, |_, got| said(got, "done mine")).await;
}

#[tokio::test]
async fn a_player_respawns_at_its_bed_and_at_the_world_spawn_once_the_bed_is_gone() {
    let (instance, _napper) = start_napper(&world("survival", 8.5, None)).await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    bed(&instance, "red_bed");
    passes(&mut bob, HEAD, RED_BED).await;
    takes_the_bed(&mut bob).await;
    walk_to_ann(&mut bob).await;

    let at_bed = |got: &[Seen]| teleported(got).is_some();
    let got = die_and_respawn(&mut ann, &mut bob, id, at_bed).await;
    let at = teleported(&got).unwrap_or_else(|| panic!("no bed respawn: {got:?}"));
    assert!((at.0 - 2.0).abs() <= 2.0 && at.2.abs() <= 2.0, "{at:?}");

    scene::block(&instance, [2, 63, 0], "air");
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
    let instance = scene::start(NETHER, "stone").await;
    let mut ann = killer(&instance).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    scene::block(&instance, [2, 63, 0], "respawn_anchor[charges=2]");
    scene::stack(&instance, "Bob", "glowstone");
    let glowstone = item("glowstone");
    let given = |got: &[Seen]| {
        got.iter()
            .any(|s| matches!(s, Seen::Screen(s) if s.total(glowstone) == 1))
    };
    seen_until(&mut bob, |_, got| given(got)).await;
    passes(&mut bob, HEAD, "respawn_anchor[charges=2]").await;
    // Orewyn charges no anchor, so the click with glowstone sets the point.
    bob.use_item_on(HEAD, BlockFace::Up, 1).await.unwrap();
    let set = |got: &[Seen]| said(got, "block.minecraft.set_spawn") && heard(got, "set_spawn");
    let got = seen_until(&mut bob, |_, got| set(got)).await;
    assert!(said(&got, "block.minecraft.set_spawn"), "{got:?}");
    let charges = |n: u8| state_of(&format!("respawn_anchor[charges={n}]"));
    assert!(heard(&got, "set_spawn"), "{got:?}");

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

/// A survival world of the Nether, where an anchor sets a respawn point.
pub(crate) const NETHER: &str = "[worlds]\nview-distance = 2\ndefault = \"orewyn:world\"\n\
     [worlds.\"orewyn:world\"]\ntype = \"minecraft:the_nether\"\ngame-mode = \"survival\"\n\
     generator = \"test:flat\"\nspawn = [8.5, 63.0, 0.5]\n";

/// Kills Bob, whose point `block` sets, and lets him leave from the death screen.
async fn dies_and_leaves(instance: &Instance, block: &str) -> TestClient {
    let mut ann = killer(instance).await;
    let mut bob = stand(instance, "Bob", 0.5).await;
    let id = target(&mut ann).await.unwrap();
    let placed = if block.ends_with("_bed") {
        bed(instance, block);
        format!("{block}[facing=east,part=head]")
    } else {
        scene::block(instance, [2, 63, 0], block);
        block.to_owned()
    };
    passes(&mut bob, HEAD, &placed).await;
    if block.ends_with("_bed") {
        takes_the_bed(&mut bob).await;
    } else {
        sets_spawn(&mut bob).await;
    }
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
    let (instance, _napper) = start_napper(&config).await;
    let _ann = dies_and_leaves(&instance, "red_bed").await;
    scene::block(&instance, [2, 63, 0], "air");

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
    let instance = scene::start(&config, "stone").await;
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
    let (instance, _napper) = start_napper(&config).await;
    let mut bob = stand(&instance, "Bob", 0.5).await;
    bed(&instance, "red_bed");
    passes(&mut bob, HEAD, RED_BED).await;
    takes_the_bed(&mut bob).await;
    walk_to_ann(&mut bob).await;
    seen(&mut bob, 200).await;
    drop(bob);
    instance.shutdown().await;

    let (instance, _napper) = start_napper(&config).await;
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
