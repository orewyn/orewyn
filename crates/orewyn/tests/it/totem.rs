//! A totem of undying saves a player from a blow that would kill (issue #1208).

use crate::common::answers::seen_until;
use crate::common::clock::InGame;
use crate::common::fights::{effects_until, no_fight_for};
use crate::common::worlds::fought_until;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, Fought, Other, Seen, TestClient};

use crate::common::building::{item, joined, start, world};
use crate::common::setups::told;
use crate::common::worlds::others_until;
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

/// Whether the client's own inventory shows `item` in `slot`.
fn shows(seen: &Seen, slot: usize, item: i32) -> bool {
    let Seen::Screen(screen) = seen else {
        return false;
    };
    screen.window == 0 && screen.at(slot).is_some_and(|i| i.item == item)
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
    let totem = item("totem_of_undying");
    told(&mut bob, |s| shows(s, 36, totem)).await;
    if off_hand {
        bob.swap_hands().await.unwrap();
        told(&mut bob, |s| shows(s, 45, totem)).await;
    }
    let spawn = |o: &Other| match o {
        Other::Spawned { id, .. } => Some(*id),
        _ => None,
    };
    let got = others_until(&mut ann, |got| got.iter().any(|o| spawn(o).is_some())).await;
    let bob_seen = got.iter().find_map(spawn).unwrap();
    Saved {
        instance,
        ann,
        bob,
        bob_seen,
    }
}

/// A blow of the sword after `ms` of the game, in which it recharges and the last blow's
/// invulnerability ends.
async fn blow(f: &mut Saved, ms: u64) {
    f.ann.others_in(Duration::from_millis(ms)).await.unwrap();
    f.ann.attack(f.bob_seen).await.unwrap();
}

/// The two blows that Bob lives through without a totem: what he saw of them.
async fn two_blows(f: &mut Saved) -> Vec<Fought> {
    let mut got = Vec::new();
    for pause in [1_000, 800] {
        blow(f, pause).await;
        let flinched = |f: &Fought| matches!(f, Fought::Flinched(_));
        got.extend(fought_until(&mut f.bob, |g| g.iter().any(flinched)).await);
    }
    got
}

fn saved(got: &[Fought]) -> bool {
    totems(got) > 0 && got.contains(&Fought::Health(1.0))
}

/// Three blows of the sword, each after the last one's invulnerability: the third would
/// kill.
async fn lethal(f: &mut Saved) -> Vec<Fought> {
    let mut got = two_blows(f).await;
    blow(f, 800).await;
    got.extend(fought_until(&mut f.bob, saved).await);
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
    let totem = Fought::Totem(f.bob_seen);
    let shown = fought_until(&mut f.ann, |g| g.contains(&totem)).await;
    assert!(shown.contains(&totem), "{shown:?}");
    no_fight_for(&mut f.bob, 800, |g| {
        matches!(g, Fought::Totem(_) | Fought::Died(_)) || *g == Fought::Health(0.0)
    })
    .await;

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
    two_blows(&mut f).await;
    blow(&mut f, 800).await;
    let gained = |got: &[Effected], id: i32, level: i32| {
        got.iter().any(|e| {
            matches!(e, Effected::Started { effect, amplifier, .. }
                if *effect == id && *amplifier == level)
        })
    };
    let effects = [(REGENERATION, 1), (ABSORPTION, 1), (FIRE_RESISTANCE, 0)];
    let got = effects_until(&mut f.bob, |got| {
        effects.iter().all(|&(id, level)| gained(got, id, level))
            && got.contains(&Effected::Absorption(8.0))
    })
    .await;
    for (id, level) in effects {
        assert!(gained(&got, id, level), "{id}: {got:?}");
    }
    assert!(got.contains(&Effected::Absorption(8.0)), "{got:?}");

    f.instance.command("give Bob diamond");
    let diamond = item("diamond");
    let given = |s: &Seen| matches!(s, Seen::Screen(s) if s.window == 0 && s.total(diamond) > 0);
    let got = seen_until(&mut f.bob, |got| got.iter().any(given)).await;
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
    let died = |got: &[Fought]| got.iter().any(|g| matches!(g, Fought::Died(_)));
    let got = fought_until(&mut f.bob, died).await;
    assert!(died(&got), "{got:?}");
    assert_eq!(totems(&got), 0, "{got:?}");
    no_fight_for(&mut f.bob, 1_000, |g| matches!(g, Fought::Totem(_))).await;
    f.instance.shutdown().await;
}
