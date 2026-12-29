//! The acts of a player that plugins hear, refuse and change (issue #1600): what the client
//! sees when each is allowed and when it is stopped.

mod interact;
mod items;

use crate::common::clock::{InGame, hurry};
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use crate::environment::teleported;
use crate::signs::{GROUND, SIGN, first_line, type_on};
use common::building::{joined, start_plugins, state_of, world};
use common::inventory::{Player, some};
use common::plugins;
use common::worlds::seen;

const SEE: &str = "test:acts-see";
const STOP: &str = "test:acts-stop";
const CHANGE: &str = "test:acts-change";

/// Every plugin of the package of these tests.
const ALL: [&str; 4] = [SEE, STOP, CHANGE, "test:interact"];

/// The package with only `on` turned on.
fn only(on: &str) -> plugins::Dir {
    let packages = plugins::package_of("orewyn_test_acts");
    ALL.iter().fold(packages, |d, id| d.toggle(id, *id == on))
}

const PLATE: [i32; 3] = [3, 63, 2];
const FARMLAND: [i32; 3] = [0, 62, 0];
const FLOOR: [i32; 3] = [2, 62, 0];

/// An instance with only the plugin `id`.
async fn start(id: &str, mode: &str, save: Option<&Path>) -> (Instance, plugins::Dir) {
    let dir = only(id);
    common::logs::capture();
    let instance = start_plugins(&dir, &world(mode, 0.5, save)).await;
    (instance, dir)
}

async fn ann_with(id: &str) -> (Instance, Player, plugins::Dir) {
    let (instance, dir) = start(id, "survival", None).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    ann.wait(500).await;
    (instance, ann, dir)
}

/// What Ann is told in the next second or so.
async fn told(ann: &mut Player) -> Vec<String> {
    ann.wait(1200).await
}

fn shows(player: &Player, [x, y, z]: [i32; 3], state: &str) -> bool {
    player.client.block_at(x, y, z) == state_of(state)
}

#[tokio::test]
async fn a_plate_waits_for_the_answer() {
    const DOWN: &str = "stone_pressure_plate[powered=true]";
    for id in [SEE, STOP] {
        let (instance, mut ann, _dir) = ann_with(id).await;
        instance.command("setblock 3 63 2 stone_pressure_plate");
        ann.until(|p| shows(p, PLATE, "stone_pressure_plate")).await;
        ann.client.move_to(3.5, 63.0, 2.5).await.unwrap();
        let got = told(&mut ann).await;
        if id == SEE {
            assert_eq!(got, ["step minecraft:stone_pressure_plate"]);
            assert!(shows(&ann, PLATE, DOWN), "allowed");
        } else {
            assert!(shows(&ann, PLATE, "stone_pressure_plate"));
        }
        instance.shutdown().await;
    }
}

/// Ann drops three blocks onto farmland.
async fn trample(instance: &Instance, ann: &mut Player) -> Vec<String> {
    // No random tick dries the farmland to dirt before Ann lands on it.
    instance.command("gamerule random_tick_speed 0");
    instance.command("setblock 0 62 0 farmland");
    ann.until(|p| shows(p, FARMLAND, "farmland")).await;
    teleported(instance, &mut ann.client, 66.0).await;
    ann.client.move_in_air(0.5, 65.0, 0.5).await.unwrap();
    ann.client.move_to(0.5, 62.9375, 0.5).await.unwrap();
    told(ann).await
}

#[tokio::test]
async fn farmland_is_trampled_unless_a_plugin_refuses() {
    hurry();
    for (id, left) in [(SEE, "dirt"), (STOP, "farmland")] {
        let (instance, mut ann, _dir) = ann_with(id).await;
        let got = trample(&instance, &mut ann).await;
        assert_eq!(
            got.contains(&"step minecraft:farmland".to_owned()),
            id == SEE,
            "{got:?}"
        );
        assert!(shows(&ann, FARMLAND, left), "{id} {got:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_sign_takes_the_text_that_the_answer_leaves() {
    hurry();
    for (id, want) in [(SEE, "typed"), (CHANGE, "ours"), (STOP, "")] {
        let (instance, mut ann, _dir) = ann_with(id).await;
        let mut bob = Player::new(joined(&instance, "Bob").await);
        instance.command("give Ann oak_sign");
        ann.until(|p| p.own.at(36) == some("oak_sign", 1)).await;
        ann.use_on(GROUND).await;
        ann.until(|p| !p.editors.is_empty()).await;
        type_on(&mut ann, SIGN, true, "typed").await;
        let got = told(&mut ann).await;
        bob.wait(300).await;
        let line = first_line(&bob).unwrap_or_default();
        assert_eq!(line, want, "{id}");
        assert_eq!(first_line(&ann).unwrap_or_default(), want, "{id}");
        assert_eq!(got.contains(&"sign typed".to_owned()), id == SEE, "{got:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn experience_is_gained_as_the_answer_says() {
    // The plugin gives 10 points, then the command does: both are asked about.
    for (id, total) in [(SEE, 20), (CHANGE, 6), (STOP, 0)] {
        let (instance, mut ann, _dir) = ann_with(id).await;
        ann.client.say("experience").await.unwrap();
        instance.command("xp add Ann 10");
        let got = told(&mut ann).await;
        let has = ann.experience.map_or(0, |(_, total)| total);
        assert_eq!(has, total, "{id} {got:?}");
        let heard = got.contains(&"experience 10 ExperienceCause::Plugin".to_owned());
        assert_eq!(heard, id == SEE, "{got:?}");
        let command = got.contains(&"experience 10 ExperienceCause::Command".to_owned());
        assert_eq!(command, id == SEE, "{got:?}");
        instance.shutdown().await;
    }
}

/// What the client is put back to, and what Ann is told, when it switches to the second slot.
async fn switch(client: &mut TestClient) -> (Vec<i32>, Vec<String>) {
    client.select_slot(1).await.unwrap();
    let got: Vec<Seen> = seen(client, 1200).await;
    let (mut back, mut messages) = (Vec::new(), Vec::new());
    for event in got {
        match event {
            Seen::HeldSlot(slot) => back.push(slot),
            Seen::Message(m) => messages.push(m),
            _ => {}
        }
    }
    (back, messages)
}

#[tokio::test]
async fn a_refused_switch_puts_the_client_back_on_the_old_slot() {
    let (instance, mut ann, _dir) = ann_with(SEE).await;
    let got = switch(&mut ann.client).await;
    assert_eq!(got, (vec![], vec!["slot 1".to_owned()]));
    instance.shutdown().await;
    let (instance, mut ann, _dir) = ann_with(STOP).await;
    assert_eq!(switch(&mut ann.client).await.0, [0]);
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_no_swing_that_a_plugin_refuses() {
    for (id, swings) in [(SEE, true), (STOP, false)] {
        let (instance, mut ann, _dir) = ann_with(id).await;
        let mut bob = joined(&instance, "Bob").await;
        bob.others_in(Duration::from_millis(500)).await.unwrap();
        ann.client.swing().await.unwrap();
        let got: Vec<Other> = bob.others_in(Duration::from_millis(1200)).await.unwrap();
        let swung = got.iter().any(|o| matches!(o, Other::Swung { .. }));
        assert_eq!(swung, swings, "{id} {got:?}");
        instance.shutdown().await;
    }
}
