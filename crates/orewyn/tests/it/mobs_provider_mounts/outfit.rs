//! What the mounts of `test:herd` wear and carry: a client dresses them by hand and in their
//! screen, fills the chest of a llama, finds it after a restart and drops it all.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Dropped, Other, Seen, TestClient};

use super::{click, empty_hand, hold, riders, summon, until_seen, world};
use crate::common::building::{HOTBAR, item};
use crate::common::inventory::Player;
use crate::common::plugins::{self, Dir};
use crate::common::worlds::{entity_kind, join, others_until, seen};

/// The first slot of the hotbar on the screen of a mount with `columns` of chest.
fn hotbar(columns: i16) -> i16 {
    2 + 3 * columns + 27
}

/// Sneaks and uses `mob`, and waits for its screen and what it holds.
async fn open(player: &mut Player, mob: i32) {
    empty_hand(&mut player.client).await;
    player.client.sneak(true).await.unwrap();
    player.mounted = None;
    player.open = None;
    click(&mut player.client, mob).await;
    player
        .until(|p| p.mounted.is_some_and(|m| m.1 == mob) && p.open.is_some())
        .await;
    player.client.sneak(false).await.unwrap();
}

/// Uses `mob` with `name` in the hand, and waits until it shows what it wears.
async fn wear(client: &mut TestClient, mob: i32, name: &str) {
    hold(client, name).await;
    click(client, mob).await;
    until_seen(client, |got| {
        got.iter()
            .any(|o| matches!(o, Other::Equipped { id, .. } if *id == mob))
    })
    .await;
}

fn at(player: &Player, slot: usize) -> Option<i32> {
    player.screen().at(slot).map(|s| s.item)
}

#[tokio::test]
async fn a_horse_wears_armour_by_hand_and_in_its_screen() {
    let (instance, mut ann) = world().await;
    let horse = summon(&instance, &mut ann, "horse").await;
    wear(&mut ann, horse, "iron_horse_armor").await;

    let mut ann = Player::new(ann);
    open(&mut ann, horse).await;
    assert_eq!(ann.mounted, Some((0, horse)));
    assert_eq!(ann.screen().size, 38);
    let armour = item("iron_horse_armor");
    assert_eq!(at(&ann, 1), Some(armour));

    // Off the body, onto the saddle slot, which does not take it, and back.
    let window = ann.window();
    ann.click(window, 1, 0, ContainerInput::Pickup).await;
    ann.until(|p| at(p, 1).is_none() && p.screen().cursor.is_some())
        .await;
    ann.click(window, 0, 0, ContainerInput::Pickup).await;
    ann.wait(500).await;
    assert_eq!(at(&ann, 0), None);
    assert_eq!(ann.screen().cursor.map(|c| c.item), Some(armour));
    ann.click(window, 1, 0, ContainerInput::Pickup).await;
    ann.until(|p| at(p, 1) == Some(armour) && p.screen().cursor.is_none())
        .await;

    // The rider's inventory key opens the same screen.
    wear(&mut ann.client, horse, "saddle").await;
    empty_hand(&mut ann.client).await;
    click(&mut ann.client, horse).await;
    riders(&mut ann.client, horse, 1).await;
    ann.mounted = None;
    ann.open = None;
    ann.client.open_vehicle_inventory().await.unwrap();
    ann.until(|p| p.mounted == Some((0, horse)) && p.open.is_some())
        .await;
    assert_eq!(at(&ann, 0), Some(item("saddle")));
    instance.shutdown().await;
}

async fn start(dir: &Dir, saved: &std::path::Path) -> (Instance, TestClient) {
    let config = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
         spawn = [0.5, 63.0, 0.5]\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
        saved.to_string_lossy()
    );
    let instance = plugins::start(dir, &config).await;
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

#[tokio::test]
async fn a_llama_keeps_what_its_chest_holds_and_drops_it_when_it_dies() {
    let dir = plugins::packages_of(&["orewyn_test_flat", "orewyn_test_herd"]);
    let tmp = tempfile::tempdir().unwrap();
    let saved = tmp.path().join("world");
    let (instance, mut ann) = start(&dir, &saved).await;
    let llama = summon(&instance, &mut ann, "llama").await;
    wear(&mut ann, llama, "red_carpet").await;
    hold(&mut ann, "chest").await;
    click(&mut ann, llama).await;

    // Beside the hand that `open` empties.
    ann.set_creative_slot(HOTBAR + 1, item("emerald"))
        .await
        .unwrap();

    // The mind gave it a strength of 2: 6 slots of chest.
    let mut ann = Player::new(ann);
    open(&mut ann, llama).await;
    assert_eq!(ann.mounted, Some((2, llama)));
    assert_eq!(ann.screen().size, 44);
    assert_eq!(at(&ann, 1), Some(item("red_carpet")));
    let window = ann.window();
    ann.click(window, hotbar(2) + 1, 0, ContainerInput::QuickMove)
        .await;
    ann.until(|p| at(p, 2) == Some(item("emerald"))).await;
    instance.shutdown().await;

    let (instance, mut ann) = start(&dir, &saved).await;
    let wanted = entity_kind("llama");
    let found = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
    };
    let llama = found(&others_until(&mut ann, |got| found(got).is_some()).await).unwrap();
    let mut ann = Player::new(ann);
    open(&mut ann, llama).await;
    assert_eq!(ann.mounted, Some((2, llama)));
    assert_eq!(at(&ann, 1), Some(item("red_carpet")));
    assert_eq!(at(&ann, 2), Some(item("emerald")));

    ann.client.attack(llama).await.unwrap();
    let wanted = ["red_carpet", "chest", "emerald"].map(item);
    let mut dropped = Vec::new();
    for _ in 0..100 {
        for event in seen(&mut ann.client, 100).await {
            if let Seen::Dropped(Dropped::Item(_, stack)) = event {
                dropped.push(stack.item);
            }
        }
        if wanted.iter().all(|w| dropped.contains(w)) {
            break;
        }
    }
    assert!(wanted.iter().all(|w| dropped.contains(w)), "{dropped:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_wild_donkey_takes_no_chest() {
    let (instance, mut ann) = world().await;
    let donkey = summon(&instance, &mut ann, "donkey").await;
    hold(&mut ann, "chest").await;
    click(&mut ann, donkey).await;
    empty_hand(&mut ann).await;
    click(&mut ann, donkey).await;
    riders(&mut ann, donkey, 1).await;
    ann.open_vehicle_inventory().await.unwrap();
    let got = seen(&mut ann, 500).await;
    assert!(
        !got.iter().any(|s| matches!(s, Seen::MountScreenOpened(..))),
        "{got:?}"
    );
    instance.shutdown().await;
}
