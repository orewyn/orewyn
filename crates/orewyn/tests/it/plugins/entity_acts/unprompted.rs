//! `break-entity`: a frame and a painting that no online player breaks (issue #3136).

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};

use super::{instance_with, player, told};
use crate::common;
use crate::common::clock::hurry;
use crate::hanging_drops::hang;
use common::building::item;
use common::inventory::Player;
use common::mobs::{dropped, removed, spawned};
use common::plugins;
use common::worlds::others_until;

pub(super) struct Scene {
    pub(super) instance: Instance,
    pub(super) ann: Player,
    pub(super) bob: Player,
    frame: i32,
    painting: i32,
    _dir: plugins::Dir,
}

/// A frame and a painting on obsidian, which no explosion takes, with only the plugin `id`.
pub(super) async fn scene(id: &str) -> Scene {
    hurry();
    let (instance, dir) = instance_with(id).await;
    let mut ann = player(&instance, "Ann", 0.5).await;
    let mut bob = player(&instance, "Bob", 2.5).await;
    let frame = hang(&instance, (&mut ann, &mut bob), ("item_frame", [0, 63, 2])).await;
    let painting = hang(&instance, (&mut ann, &mut bob), ("painting", [1, 63, 2])).await;
    scene::block(&instance, [0, 63, 2], "obsidian");
    scene::block(&instance, [1, 63, 2], "obsidian");
    Scene {
        instance,
        ann,
        bob,
        frame,
        painting,
        _dir: dir,
    }
}

async fn fill(s: &mut Scene) {
    scene::give(&s.instance, "Ann", "diamond", 1);
    s.ann.until(|a| a.own.total(item("diamond")) == 1).await;
    s.ann
        .client
        .use_entity(s.frame, InteractionHand::MainHand)
        .await
        .unwrap();
    s.ann.until(|a| a.own.total(item("diamond")) == 0).await;
}

/// Takes both players out of the reach of a blast, and out of the mind of a creeper.
pub(super) fn step_back(s: &Scene) {
    scene::gamemode(&s.instance, "Ann", "creative");
    scene::gamemode(&s.instance, "Bob", "creative");
    scene::teleport(&s.instance, "Ann", [0.5, 63.0, -14.5]);
    scene::teleport(&s.instance, "Bob", [2.5, 63.0, -14.5]);
}

/// What Bob sees until `done` holds, and what was on its way by then: a cow that is summoned
/// after it comes last.
pub(super) async fn watch(s: &mut Scene, done: impl Fn(&[Other]) -> bool) -> Vec<Other> {
    let mut got = others_until(&mut s.bob.client, &done).await;
    assert!(done(&got), "{got:?}");
    scene::summon(&s.instance, "cow", [-3.0, 63.0, -12.0], "{NoAI:1b}");
    let after = others_until(&mut s.bob.client, |got| spawned(got, "cow") > 0).await;
    got.extend(after);
    got
}

fn kept(got: &[Other], s: &Scene) {
    for id in [s.frame, s.painting] {
        assert!(!removed(got, id), "{id}: {got:?}");
    }
    let found = dropped(got);
    for name in ["item_frame", "diamond", "painting"] {
        assert!(!found.contains(&item(name)), "{name}: {got:?}");
    }
}

/// Has a dispenser in front of the cell at `x` shoot one snowball.
fn dispense(s: &Scene, x: i32) {
    scene::block(
        &s.instance,
        [x, 63, 0],
        "dispenser[facing=south]{Items:[{Slot:0b,id:\"minecraft:snowball\",count:1}]}",
    );
    scene::block(&s.instance, [x, 63, -1], "redstone_block");
}

const ASKED_OF_A_BLAST: [&str; 2] = [
    "kept explosion all item_frame",
    "kept explosion all painting",
];

/// Waits for the plugin to be asked about a blast, and sees that both stayed.
async fn stayed(mut s: Scene) {
    told(&mut s.ann, &ASKED_OF_A_BLAST).await;
    let got = watch(&mut s, |_| true).await;
    kept(&got, &s);
    s.instance.shutdown().await;
}

#[tokio::test]
async fn a_kept_frame_and_painting_outlast_tnt_that_no_player_lit() {
    let mut s = scene("test:entity-acts-guard").await;
    fill(&mut s).await;
    step_back(&s);
    scene::block(&s.instance, [3, 63, 0], "tnt");
    scene::block(&s.instance, [3, 63, -1], "redstone_block");
    stayed(s).await;
}

#[tokio::test]
async fn a_kept_frame_and_painting_outlast_a_creeper() {
    let mut s = scene("test:entity-acts-guard").await;
    fill(&mut s).await;
    // The creeper of `test:stock` goes off by itself while a player holds gunpowder; resistance
    // keeps her alive.
    scene::effect(&s.instance, "Ann", "resistance", 60, 4);
    // Into the slot that the diamond left, which is the one in her hand.
    scene::give(&s.instance, "Ann", "gunpowder", 1);
    scene::summon(&s.instance, "creeper", [0.5, 63.0, -1.5], "");
    stayed(s).await;
}

#[tokio::test]
async fn a_kept_frame_and_painting_outlast_the_shots_of_a_dispenser() {
    let mut s = scene("test:entity-acts-guard").await;
    // Empty first, and then with an item, which a shot would knock out.
    dispense(&s, 0);
    told(&mut s.ann, &["kept projectile all item_frame"]).await;
    scene::block(&s.instance, [0, 63, -1], "air");
    fill(&mut s).await;
    dispense(&s, 0);
    told(&mut s.ann, &["kept projectile item item_frame"]).await;
    dispense(&s, 1);
    told(&mut s.ann, &["kept projectile all painting"]).await;
    let got = watch(&mut s, |_| true).await;
    kept(&got, &s);
    s.instance.shutdown().await;
}

#[tokio::test]
async fn a_kept_stand_outlasts_the_arrow_of_a_dispenser() {
    let mut s = scene("test:entity-acts-guard").await;
    scene::give(&s.instance, "Ann", "armor_stand", 1);
    s.ann.until(|a| a.own.total(item("armor_stand")) == 1).await;
    s.ann
        .client
        .use_item_on([3, 62, 2], BlockFace::Up, 2)
        .await
        .unwrap();
    s.ann.until(|a| a.own.total(item("armor_stand")) == 0).await;
    scene::block(
        &s.instance,
        [3, 63, 0],
        "dispenser[facing=south]{Items:[{Slot:0b,id:\"minecraft:arrow\",count:1}]}",
    );
    scene::block(&s.instance, [3, 63, -1], "redstone_block");
    told(&mut s.ann, &["kept projectile all armor_stand"]).await;
    let got = watch(&mut s, |_| true).await;
    assert!(!dropped(&got).contains(&item("armor_stand")), "{got:?}");
    s.instance.shutdown().await;
}

#[tokio::test]
async fn a_frame_whose_support_is_gone_is_asked_about_again() {
    let mut s = scene("test:entity-acts-guard").await;
    fill(&mut s).await;
    scene::block(&s.instance, [0, 63, 2], "air");
    scene::block(&s.instance, [1, 63, 2], "air");
    let asked = ["kept support all item_frame", "kept support all painting"];
    told(&mut s.ann, &asked).await;
    let gone = [s.frame, s.painting];
    let got = watch(&mut s, |got| gone.iter().all(|&id| removed(got, id))).await;
    let mut found = dropped(&got);
    found.sort_unstable();
    let mut wanted = ["item_frame", "diamond", "painting"].map(item);
    wanted.sort_unstable();
    assert_eq!(found, wanted, "{got:?}");
    s.instance.shutdown().await;
}

#[tokio::test]
async fn what_no_plugin_keeps_breaks_and_a_players_shot_is_not_heard_twice() {
    let mut s = scene("test:entity-acts-see").await;
    // Filled first: what the shot below drops would take the place in Ann's hand.
    fill(&mut s).await;
    // Ann's own snowball asks as her hand does.
    scene::give(&s.instance, "Ann", "snowball", 1);
    s.ann.until(|a| a.own.total(item("snowball")) == 1).await;
    s.ann
        .client
        .use_item(InteractionHand::MainHand, (-34.0, 31.0), 10)
        .await
        .unwrap();
    let mut heard = told(&mut s.ann, &["break-hanging"]).await;

    // The dispenser's shot is the first that asks `break-entity`.
    let first = "break-entity projectile item item_frame";
    dispense(&s, 0);
    heard.extend(told(&mut s.ann, &[first]).await);
    assert!(
        heard
            .iter()
            .all(|m| !m.starts_with("break-entity") || m == first),
        "{heard:?}"
    );
    let got = watch(&mut s, |got| dropped(got).contains(&item("diamond"))).await;
    assert!(!removed(&got, s.frame), "{got:?}");

    // A lost support breaks what nothing keeps.
    scene::block(&s.instance, [0, 63, 2], "air");
    told(&mut s.ann, &["break-entity support all item_frame"]).await;
    let frame = s.frame;
    watch(&mut s, |got| removed(got, frame)).await;
    s.instance.shutdown().await;
}
