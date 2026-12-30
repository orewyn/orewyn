//! The grindstone by hand: what it strips and repairs, what it pays and how it sounds.

use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Seen, Stack, TestClient};

use super::{ann_with, place_and_open};
use crate::common::building::{item, joined, start, world};
use crate::common::inventory::some;
use crate::common::worlds::{seen, until};
use crate::enchanted_tools::equip;

/// Sharpness in the enchantment registry.
const SHARPNESS: (i32, i32) = (33, 3);
/// The level event of a used grindstone.
const GROUND: i32 = 1042;

#[tokio::test]
async fn a_grindstone_repairs_two_swords_strips_them_and_pays() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_with(&instance, &["grindstone"]).await;
    equip(&instance, &mut ann, 37, "diamond_sword", SHARPNESS, 1000).await;
    equip(&instance, &mut ann, 38, "diamond_sword", SHARPNESS, 1000).await;
    instance.command("gamemode survival Ann");
    ann.wait(300).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    // Two inputs, the result and 27 main slots are before the hotbar.
    for from in [31, 32] {
        ann.click(window, from, 0, ContainerInput::QuickMove).await;
    }
    let repaired = Stack {
        item: item("diamond_sword"),
        count: 1,
        damage: 361,
    };
    ann.until_shows(&[(2, Some(repaired))]).await;
    let made = ann.screen().slots.iter().find(|s| s.0 == 2).unwrap().1;
    // What the two had left and a twentieth of a new sword: 561 + 561 + 78 of 1561.
    assert_eq!((made.item, made.damage), (item("diamond_sword"), 361));
    let enchanted = |c: &(usize, String)| c.0 == 2 && c.1.contains("Enchantments");
    assert!(
        !ann.screen().components.iter().any(enchanted),
        "{:?}",
        ann.screen()
    );

    // Bob only listens.
    let mut bob = joined(&instance, "Bob").await;
    seen(&mut bob, 600).await;
    ann.click(window, 2, 0, ContainerInput::Pickup).await;
    let ground = |s: &Seen| matches!(s, Seen::LevelEvent(e, ..) if *e == GROUND);
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let heard = until(&mut bob, read, |got| got.iter().any(ground)).await;
    assert!(heard.iter().any(ground), "{heard:?}");
    // The orbs of Sharpness III reach Ann.
    ann.until(|ann| ann.experience.is_some_and(|e| e.1 > 0))
        .await;
    assert_eq!(ann.screen().at(0), None);
    assert_eq!(ann.screen().at(1), None);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_grindstone_takes_only_what_wears_or_is_enchanted() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_with(&instance, &["grindstone", "stone 4", "iron_pickaxe"]).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    ann.until(|p| p.open.is_some()).await;
    ann.click_shown(window, 31, 0, ContainerInput::Pickup).await;
    ann.click_shown(window, 0, 0, ContainerInput::Pickup).await;
    assert_eq!(ann.screen().at(0), None);
    ann.click(window, 31, 0, ContainerInput::Pickup).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    // One tool without enchantments has nothing to lose.
    ann.until_shows(&[(0, some("iron_pickaxe", 1)), (2, None)])
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_unclaimed_grindstone_without_vanilla_crafting_takes_items_and_makes_nothing() {
    let off = "[plugins.\"vanilla:crafting\"]\nenabled = false\n";
    let instance = start(&(world("survival", 0.5, None) + off), "stone").await;
    let mut ann = ann_with(&instance, &["grindstone", "stone 4", "iron_pickaxe"]).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    for from in [31, 32] {
        ann.click(window, from, 0, ContainerInput::QuickMove).await;
    }
    ann.until_shows(&[(0, some("iron_pickaxe", 1)), (1, None), (2, None)])
        .await;
    instance.shutdown().await;
}
