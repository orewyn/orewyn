//! The grindstone by hand: what it strips and repairs, what it pays and how it sounds.

use crate::common::clock::hurry;
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{ann_with, place_and_open};
use crate::common::building::{item, joined, start, world};
use crate::common::inventory::some;
use crate::common::worlds::seen;
use crate::enchanted_tools::equip;

/// Sharpness in the enchantment registry.
const SHARPNESS: (i32, i32) = (33, 3);
/// The level event of a used grindstone.
const GROUND: i32 = 1042;

#[tokio::test]
async fn a_grindstone_repairs_two_swords_strips_them_and_pays() {
    hurry();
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
    ann.wait(400).await;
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
    let heard = seen(&mut bob, 600).await;
    let ground = |s: &Seen| matches!(s, Seen::LevelEvent(e, ..) if *e == GROUND);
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
    hurry();
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_with(&instance, &["grindstone", "stone 4", "iron_pickaxe"]).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    ann.click(window, 31, 0, ContainerInput::Pickup).await;
    ann.click(window, 0, 0, ContainerInput::Pickup).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), None);
    ann.click(window, 31, 0, ContainerInput::Pickup).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), some("iron_pickaxe", 1));
    // One tool without enchantments has nothing to lose.
    assert_eq!(ann.screen().at(2), None);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_unclaimed_grindstone_without_vanilla_crafting_takes_items_and_makes_nothing() {
    hurry();
    let off = "[plugins.\"vanilla:crafting\"]\nenabled = false\n";
    let instance = start(&(world("survival", 0.5, None) + off), "stone").await;
    let mut ann = ann_with(&instance, &["grindstone", "stone 4", "iron_pickaxe"]).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    for from in [31, 32] {
        ann.click(window, from, 0, ContainerInput::QuickMove).await;
    }
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), some("iron_pickaxe", 1));
    assert_eq!((ann.screen().at(1), ann.screen().at(2)), (None, None));
    instance.shutdown().await;
}
