//! `break-entity`: a frame and a painting that no online player breaks (issue #3136).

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
    instance.command("setblock 0 63 2 obsidian");
    instance.command("setblock 1 63 2 obsidian");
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
    s.instance.command("give Ann diamond");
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
    s.instance.command("gamemode creative Ann");
    s.instance.command("gamemode creative Bob");
    s.instance.command("tp Ann 0.5 63 -14.5");
    s.instance.command("tp Bob 2.5 63 -14.5");
}

/// What Bob sees until `done` holds, and what was on its way by then: a cow that is summoned
/// after it comes last.
pub(super) async fn watch(s: &mut Scene, done: impl Fn(&[Other]) -> bool) -> Vec<Other> {
    let mut got = others_until(&mut s.bob.client, &done).await;
    assert!(done(&got), "{got:?}");
    s.instance.command("summon cow -3 63 -12 {NoAI:1b}");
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
    s.instance.command(&format!(
        "setblock {x} 63 0 dispenser[facing=south]{{Items:[{{Slot:0b,id:\"minecraft:snowball\",count:1}}]}}"
    ));
    s.instance
        .command(&format!("setblock {x} 63 -1 redstone_block"));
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
    s.instance.command("setblock 3 63 0 tnt");
    s.instance.command("setblock 3 63 -1 redstone_block");
    stayed(s).await;
}

#[tokio::test]
async fn a_kept_frame_and_painting_outlast_a_creeper() {
    let mut s = scene("test:entity-acts-guard").await;
    fill(&mut s).await;
    // The creeper of `test:stock` goes off by itself while a player holds gunpowder; resistance
    // keeps her alive.
    s.instance.command("effect give Ann resistance 60 4");
    // Into the slot that the diamond left, which is the one in her hand.
    s.instance.command("give Ann gunpowder");
    s.instance.command("summon creeper 0.5 63 -1.5");
    stayed(s).await;
}

#[tokio::test]
async fn a_kept_frame_and_painting_outlast_the_shots_of_a_dispenser() {
    let mut s = scene("test:entity-acts-guard").await;
    // Empty first, and then with an item, which a shot would knock out.
    dispense(&s, 0);
    told(&mut s.ann, &["kept projectile all item_frame"]).await;
    s.instance.command("setblock 0 63 -1 air");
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
    s.instance.command("give Ann armor_stand");
    s.ann.until(|a| a.own.total(item("armor_stand")) == 1).await;
    s.ann
        .client
        .use_item_on([3, 62, 2], BlockFace::Up, 2)
        .await
        .unwrap();
    s.ann.until(|a| a.own.total(item("armor_stand")) == 0).await;
    s.instance.command(
        "setblock 3 63 0 dispenser[facing=south]{Items:[{Slot:0b,id:\"minecraft:arrow\",count:1}]}",
    );
    s.instance.command("setblock 3 63 -1 redstone_block");
    told(&mut s.ann, &["kept projectile all armor_stand"]).await;
    let got = watch(&mut s, |_| true).await;
    assert!(!dropped(&got).contains(&item("armor_stand")), "{got:?}");
    s.instance.shutdown().await;
}

#[tokio::test]
async fn a_frame_whose_support_is_gone_is_asked_about_again() {
    let mut s = scene("test:entity-acts-guard").await;
    fill(&mut s).await;
    s.instance.command("setblock 0 63 2 air");
    s.instance.command("setblock 1 63 2 air");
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
    s.instance.command("give Ann snowball");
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
    s.instance.command("setblock 0 63 2 air");
    told(&mut s.ann, &["break-entity support all item_frame"]).await;
    let frame = s.frame;
    watch(&mut s, |got| removed(got, frame)).await;
    s.instance.shutdown().await;
}
