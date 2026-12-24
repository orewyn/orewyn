//! A player dies and respawns: what it drops and keeps, what everyone is told, and where it
//! comes back (issue #200).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;
use crate::statistics::Screen;
use common::building::{item, joined, start, world};
use common::inventory::Player;
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Dropped, Fought, Other, Seen, TestClient};

struct Fight {
    instance: Instance,
    ann: TestClient,
    bob: TestClient,
    /// Bob as Ann's client numbers it.
    bob_seen: i32,
}

/// Ann with a netherite sword and Bob with five diamonds, a step apart.
async fn fight(rules: &[&str]) -> Fight {
    fight_in(&world("survival", 0.5, None), rules).await
}

async fn fight_in(config: &str, rules: &[&str]) -> Fight {
    let instance = start(config, "stone").await;
    for rule in rules {
        instance.command(&format!("gamerule {rule}"));
    }
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(2.0, 63.0, 0.5).await.unwrap();
    instance.command("give Ann netherite_sword");
    instance.command("give Bob diamond 5");
    let got = ann.others_for(Duration::from_millis(1_000)).await.unwrap();
    let bob_seen = spawned(&got).unwrap_or_else(|| panic!("Ann does not see Bob: {got:?}"));
    seen(&mut bob, 100).await;
    Fight {
        instance,
        ann,
        bob,
        bob_seen,
    }
}

fn spawned(got: &[Other]) -> Option<i32> {
    got.iter().find_map(|o| match o {
        Other::Spawned { id, .. } => Some(*id),
        _ => None,
    })
}

impl Fight {
    /// Three blows of the sword, each after the last one's invulnerability.
    async fn kill(&mut self) -> Vec<Fought> {
        let mut got = Vec::new();
        for _ in 0..3 {
            self.ann.attack(self.bob_seen).await.unwrap();
            let time = Duration::from_millis(800);
            got.extend(self.bob.fought_for(time).await.unwrap());
        }
        got
    }
}

/// The diamonds in Bob's own window, as last shown.
fn carried(got: &[Seen]) -> Option<i32> {
    got.iter().rev().find_map(|s| match s {
        Seen::Screen(s) if s.window == 0 => Some(s.total(item("diamond"))),
        _ => None,
    })
}

fn respawned(got: &[Seen]) -> Option<(f64, f64, f64)> {
    got.iter().find_map(|s| match s {
        Seen::Respawn { position, .. } => Some(*position),
        _ => None,
    })
}

const SLAIN: &str = "death.attack.player(Bob,Ann)";

#[tokio::test]
async fn a_slain_player_drops_its_things_and_respawns_at_the_spawn_point() {
    let mut f = fight(&[]).await;
    f.bob.move_to(2.0, 63.0, 1.5).await.unwrap();
    let got = f.kill().await;
    assert!(got.contains(&Fought::Health(0.0)), "{got:?}");
    assert!(got.contains(&Fought::Died(SLAIN.to_owned())), "{got:?}");
    assert!(
        got.contains(&Fought::Translated(SLAIN.to_owned())),
        "{got:?}"
    );
    assert!(got.contains(&Fought::ImmediateRespawn(false)), "{got:?}");

    // The others are told, see it fall, and then see the body no more.
    let shown = f.ann.fought_for(Duration::from_millis(100)).await.unwrap();
    assert!(
        shown.contains(&Fought::Translated(SLAIN.to_owned())),
        "{shown:?}"
    );
    assert!(shown.contains(&Fought::Fell(f.bob_seen)), "{shown:?}");

    // As vanilla, `@e` finds no dead player and `@a` does.
    f.instance
        .command("execute as @e[name=Bob] run give Ann gold_ingot");
    f.instance
        .command("execute as @a[name=Bob] run give Ann emerald");
    let got = seen(&mut f.ann, 500).await;
    let held = |name| {
        got.iter().rev().find_map(|s| match s {
            Seen::Screen(s) if s.window == 0 => Some(s.total(item(name))),
            _ => None,
        })
    };
    assert_eq!(held("emerald"), Some(1), "{got:?}");
    assert_eq!(held("gold_ingot"), Some(0), "{got:?}");

    f.bob.respawn().await.unwrap();
    let got = seen(&mut f.bob, 1_500).await;
    assert_eq!(respawned(&got), Some((0.5, 63.0, 0.5)), "{got:?}");
    assert_eq!(carried(&got), Some(0), "{got:?}");

    // Ann sees Bob again, and Bob can be hurt again from full health.
    let back = f.ann.others_for(Duration::from_millis(500)).await.unwrap();
    let bob_seen = spawned(&back).unwrap_or_else(|| panic!("Bob did not come back: {back:?}"));
    f.bob.move_to(2.0, 63.0, 0.5).await.unwrap();
    f.ann.others_for(Duration::from_millis(700)).await.unwrap();
    f.ann.attack(bob_seen).await.unwrap();
    let got = f.bob.fought_for(Duration::from_millis(600)).await.unwrap();
    assert!(got.contains(&Fought::Health(12.0)), "{got:?}");

    // Read last: asking takes what else has arrived. The death screen asks for none.
    let ann = Screen::ask(&mut f.ann).await;
    assert_eq!(ann.custom("player_kills"), Some(1));
    assert_eq!(ann.of("killed", "minecraft:entity_type", "player"), Some(1));
    let bob = Screen::ask(&mut f.bob).await;
    assert_eq!(bob.custom("deaths"), Some(1));
    assert_eq!(
        bob.of("killed_by", "minecraft:entity_type", "player"),
        Some(1)
    );
    f.instance.shutdown().await;
}

#[tokio::test]
async fn keep_inventory_immediate_respawn_and_silent_deaths_follow_the_rules() {
    let rules = [
        "keep_inventory true",
        "immediate_respawn true",
        "show_death_messages false",
    ];
    let mut f = fight(&rules).await;
    let got = f.kill().await;
    assert!(got.contains(&Fought::ImmediateRespawn(true)), "{got:?}");
    assert!(got.contains(&Fought::Died(String::new())), "{got:?}");
    let told = |f: &Fought| matches!(f, Fought::Translated(_));
    assert!(!got.iter().any(told), "{got:?}");

    f.bob.respawn().await.unwrap();
    let got = seen(&mut f.bob, 1_500).await;
    assert_eq!(respawned(&got), Some((0.5, 63.0, 0.5)), "{got:?}");
    assert_eq!(carried(&got), Some(5), "{got:?}");
    assert!(got.contains(&Seen::HeldSlot(0)), "{got:?}");
    f.instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_leaves_while_dead_comes_back_at_the_spawn_point() {
    let dir = tempfile::tempdir().unwrap();
    let mut f = fight_in(
        &world("survival", 0.5, Some(&dir.path().join("world"))),
        &[],
    )
    .await;
    f.bob.move_to(2.0, 63.0, 1.5).await.unwrap();
    let got = f.kill().await;
    assert!(got.contains(&Fought::Died(SLAIN.to_owned())), "{got:?}");
    drop(f.bob);
    f.ann.others_for(Duration::from_millis(500)).await.unwrap();

    let mut bob = joined(&f.instance, "Bob").await;
    // Where Bob now is, and that it is alive, show in a blow that lands.
    let got = f.ann.others_for(Duration::from_millis(700)).await.unwrap();
    let at = got.iter().find_map(|o| match o {
        Other::Spawned { id, position, .. } => Some((*id, *position)),
        _ => None,
    });
    let (bob_seen, position) = at.unwrap_or_else(|| panic!("Bob did not come back: {got:?}"));
    assert_eq!(position, (0.5, 63.0, 0.5));
    f.ann.attack(bob_seen).await.unwrap();
    let got = bob.fought_for(Duration::from_millis(600)).await.unwrap();
    assert!(got.contains(&Fought::Health(12.0)), "{got:?}");
    f.instance.shutdown().await;
}

#[tokio::test]
async fn a_death_with_a_full_crafting_grid_drops_no_result() {
    let mut f = fight(&[]).await;
    f.instance.command("clear Bob");
    f.instance.command("give Bob oak_log");
    let mut bob = Player::new(f.bob);
    bob.wait(300).await;
    // The log goes from the hotbar into the grid, which shows four planks.
    bob.pick(36).await;
    bob.pick(1).await;
    bob.wait(300).await;
    assert_eq!(bob.own.total(item("oak_planks")), 4, "{:?}", bob.own);
    f.bob = bob.client;
    f.kill().await;
    let got = seen(&mut f.ann, 500).await;
    let dropped = |name| {
        got.iter().any(
            |s| matches!(s, Seen::Dropped(Dropped::Item(_, stack)) if stack.item == item(name)),
        )
    };
    assert!(dropped("oak_log") && !dropped("oak_planks"), "{got:?}");
    f.instance.shutdown().await;
}
