//! A totem of undying saves a player from a blow that would kill (issue #1208).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, Fought, Other, Seen, TestClient};

use crate::common::building::{item, joined, start, world};
use crate::common::worlds::seen;
use crate::statistics::Screen;

// IDs in vanilla's registry of effects.
const REGENERATION: i32 = 9;
const FIRE_RESISTANCE: i32 = 11;
const ABSORPTION: i32 = 21;

struct Saved {
    instance: Instance,
    ann: TestClient,
    bob: TestClient,
    bob_seen: i32,
}

/// Ann with a netherite sword, and Bob a step away with a totem in his main hand, or in
/// his off hand.
async fn arena(folder: &Path, off_hand: bool) -> Saved {
    let instance = start(&world("survival", 0.5, Some(folder)), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(2.0, 63.0, 0.5).await.unwrap();
    instance.command("give Ann netherite_sword");
    instance.command("give Bob totem_of_undying");
    if off_hand {
        seen(&mut bob, 500).await;
        bob.swap_hands().await.unwrap();
    }
    let got = ann.others_for(Duration::from_millis(1_000)).await.unwrap();
    let bob_seen = got.iter().find_map(|o| match o {
        Other::Spawned { id, .. } => Some(*id),
        _ => None,
    });
    seen(&mut bob, 100).await;
    Saved {
        instance,
        ann,
        bob,
        bob_seen: bob_seen.unwrap(),
    }
}

/// Three blows of the sword, each after the last one's invulnerability: the third would
/// kill.
async fn lethal(f: &mut Saved) -> Vec<Fought> {
    let mut got = Vec::new();
    for _ in 0..3 {
        f.ann.attack(f.bob_seen).await.unwrap();
        let time = Duration::from_millis(800);
        got.extend(f.bob.fought_for(time).await.unwrap());
    }
    got
}

fn totems(got: &[Fought]) -> usize {
    got.iter().filter(|f| matches!(f, Fought::Totem(_))).count()
}

async fn saves(off_hand: bool) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let mut f = arena(&folder, off_hand).await;
    let got = lethal(&mut f).await;
    assert_eq!(totems(&got), 1, "{got:?}");
    assert!(got.contains(&Fought::Health(1.0)), "{got:?}");
    assert!(!got.contains(&Fought::Health(0.0)), "{got:?}");
    assert!(!got.iter().any(|g| matches!(g, Fought::Died(_))), "{got:?}");

    // Those who see it see the animation too.
    let shown = f.ann.fought_for(Duration::from_millis(100)).await.unwrap();
    assert!(shown.contains(&Fought::Totem(f.bob_seen)), "{shown:?}");

    // Read last: asking takes what else has arrived.
    let statistics = Screen::ask(&mut f.bob).await;
    assert_eq!(statistics.item("used", "totem_of_undying"), Some(1));
    assert_eq!(statistics.custom("deaths"), None);
    f.instance.shutdown().await;

    let mut files = std::fs::read_dir(folder.join("players/advancements")).unwrap();
    let earned = files.any(|file| {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        let saved: serde_json::Value = serde_json::from_str(&text).unwrap();
        saved["minecraft:adventure/totem_of_undying"]["criteria"]["used_totem"].is_string()
    });
    assert!(earned);
}

#[tokio::test]
async fn a_totem_in_the_main_hand_saves_its_holder() {
    saves(false).await;
}

#[tokio::test]
async fn a_totem_in_the_off_hand_saves_its_holder() {
    saves(true).await;
}

#[tokio::test]
async fn a_used_totem_is_gone_and_leaves_its_effects() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = arena(&dir.path().join("world"), false).await;
    for _ in 0..2 {
        f.ann.attack(f.bob_seen).await.unwrap();
        f.bob.fought_for(Duration::from_millis(800)).await.unwrap();
    }
    f.ann.attack(f.bob_seen).await.unwrap();
    let got = f
        .bob
        .effected_for(Duration::from_millis(800))
        .await
        .unwrap();
    for (id, level) in [(REGENERATION, 1), (ABSORPTION, 1), (FIRE_RESISTANCE, 0)] {
        let started = got.iter().any(|e| {
            matches!(e, Effected::Started { effect, amplifier, .. }
                if *effect == id && *amplifier == level)
        });
        assert!(started, "{id}: {got:?}");
    }
    assert!(got.contains(&Effected::Absorption(8.0)), "{got:?}");

    f.instance.command("give Bob diamond");
    let got = seen(&mut f.bob, 500).await;
    let held = got.iter().rev().find_map(|s| match s {
        Seen::Screen(s) if s.window == 0 => Some(s.total(item("totem_of_undying"))),
        _ => None,
    });
    assert_eq!(held, Some(0), "{got:?}");
    f.instance.shutdown().await;
}

#[tokio::test]
async fn the_void_kills_a_player_who_holds_a_totem() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = arena(&dir.path().join("world"), false).await;
    // A teleport, so that no fall is counted on the way.
    f.instance.command("tp Bob 2 -200 0.5");
    let got = f
        .bob
        .fought_for(Duration::from_millis(4_000))
        .await
        .unwrap();
    assert!(got.iter().any(|g| matches!(g, Fought::Died(_))), "{got:?}");
    assert_eq!(totems(&got), 0, "{got:?}");
    f.instance.shutdown().await;
}
