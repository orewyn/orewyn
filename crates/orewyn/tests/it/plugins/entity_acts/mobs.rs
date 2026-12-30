//! `leash-entity`, `unleash-entity` and `shear-entity`.

use orewyn::tools::testclient::Other;

use super::instance_with;
use crate::common;
use common::building::{HOTBAR, item};
use common::farm::{Farm, farm_on, has, untied};
use common::mobs::{byte, dropped};
use common::worlds::others_until;

/// The inventory slot of the first hotbar slot.
const HELD: usize = HOTBAR as usize;
/// The metadata index of the looks of a sheep.
const SHEEP: u8 = 18;

/// A farm of `kind` with only the plugin `id`, and Ann holding `tool`.
async fn farm(id: &str, kind: &str, data: &str, tool: &str) -> (Farm, common::plugins::Dir) {
    let (instance, dir) = instance_with(id).await;
    (Box::pin(farm_on(instance, kind, data, tool)).await, dir)
}

fn tied(of: &[Other]) -> bool {
    of.iter()
        .any(|o| matches!(o, Other::Linked { dest, .. } if *dest != 0))
}

#[tokio::test]
async fn a_lead_is_tied_and_taken_off_and_heard() {
    let (mut farm, _dir) = farm("test:entity-acts-see", "cow", "", "lead").await;
    let used = farm.click().await;
    assert!(tied(&used.got), "{used:?}");
    assert!(used.told.iter().any(|m| m == "leash hand"), "{used:?}");

    let used = farm.click().await;
    assert!(untied(&used.got), "{used:?}");
    assert!(used.told.iter().any(|m| m == "unleash"), "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_lead_passed_on_to_a_mob_is_heard() {
    let (mut farm, _dir) = farm("test:entity-acts-see", "cow", "", "lead").await;
    farm.click().await;
    farm.instance.command("summon cow 0.5 63 1.5");
    let second = |o: &Other| match o {
        Other::Spawned { id, .. } if *id != farm.mob => Some(*id),
        _ => None,
    };
    let got = others_until(&mut farm.ann, |got| got.iter().any(|o| second(o).is_some())).await;
    farm.mob = got.iter().find_map(second).unwrap();
    farm.ann.sneak(true).await.unwrap();
    let used = farm.click().await;
    assert!(used.told.iter().any(|m| m == "leash entity"), "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_stopped_lead_stays_in_hand() {
    let (mut farm, _dir) = farm("test:entity-acts-stop", "cow", "", "lead").await;
    let used = farm.click().await;
    assert!(!tied(&used.got), "{used:?}");
    // The client is shown the lead that it thinks it used.
    let held = used.screen.as_ref().and_then(|s| s.at(HELD)).unwrap();
    assert_eq!((held.item, held.count), (item("lead"), 1), "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_kept_lead_is_not_taken_off() {
    let (mut farm, _dir) = farm("test:entity-acts-keep", "cow", "", "lead").await;
    let used = farm.click().await;
    assert!(tied(&used.got), "{used:?}");

    let used = farm.click().await;
    assert!(!untied(&used.got), "{used:?}");
    assert_eq!(dropped(&used.got), Vec::<i32>::new(), "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn shearing_is_heard_with_its_drops() {
    let (mut farm, _dir) = farm("test:entity-acts-see", "sheep", "{}", "shears").await;
    let used = farm.click().await;
    let wool = dropped(&used.got);
    assert!(!wool.is_empty(), "{used:?}");
    assert_eq!(byte(&used.got, farm.mob, SHEEP), Some(0x10), "{used:?}");
    assert!(used.told.iter().any(|m| m == "shear 1"), "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_stopped_shearing_leaves_the_wool_and_the_shears_whole() {
    let (mut farm, _dir) = farm("test:entity-acts-stop", "sheep", "{}", "shears").await;
    let used = farm.click().await;
    assert_eq!(dropped(&used.got), Vec::<i32>::new(), "{used:?}");
    assert_eq!(byte(&used.got, farm.mob, SHEEP), None, "{used:?}");
    assert!(
        !has(&used.heard, "Player minecraft:entity.sheep.shear"),
        "{used:?}"
    );
    let shears = used.screen.as_ref().and_then(|s| s.at(HELD));
    assert_eq!(shears.map_or(0, |s| s.damage), 0, "{used:?}");
    farm.instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_changes_what_shearing_drops() {
    let (mut farm, _dir) = farm("test:entity-acts-change", "sheep", "{}", "shears").await;
    let used = farm.click().await;
    assert_eq!(dropped(&used.got), [item("diamond")], "{used:?}");
    assert_eq!(byte(&used.got, farm.mob, SHEEP), Some(0x10), "{used:?}");
    farm.instance.shutdown().await;
}
