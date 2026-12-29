//! A claimed grindstone: a client gets what `test:stations` says and the experience of its
//! answer
//! ([ADR-0717](../../../../../../docs/adr/ADR-0717-plugins-run-grindstones-and-the-core-runs-looms.md)).

use crate::common::clock::hurry;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{BLOCK, Dir, place, start_plugins, stations};
use crate::common::building::{joined, world};
use crate::common::inventory::{Player, some};
use crate::enchanted_tools::equip;

/// Sharpness III.
const SHARPNESS: (i32, i32) = (33, 3);
/// The level event of a used grindstone.
const GROUND: i32 = 1042;

/// Ann at an open grindstone, with the enchanted `swords` in the second and third slots of
/// her hotbar, which are the slots 31 and 32 of the screen. `extra` goes after the config of
/// the world.
async fn at_a_grindstone(swords: &[&str], extra: &str) -> (Dir, Instance, Player) {
    let dir = stations();
    let instance = start_plugins(&dir, &(world("survival", 0.5, None) + extra)).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    place(&instance, &mut ann, "grindstone", &[]).await;
    for (slot, sword) in (37..).zip(swords) {
        equip(&instance, &mut ann, slot, sword, SHARPNESS, 0).await;
    }
    instance.command("gamemode survival Ann");
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(BLOCK).await;
    ann.wait(300).await;
    (dir, instance, ann)
}

/// Waits until Ann, moved to the block, has collected the orbs of one take: seven points.
async fn paid(instance: &Instance, ann: &mut Player) {
    instance.command("tp Ann 2.5 63.5 0.5");
    ann.until(|p| p.experience.is_some_and(|e| e.1 == 7)).await;
}

/// Shift clicks the sword of the screen's slot `from` into the grindstone.
async fn put_from(ann: &mut Player, from: i16) {
    let window = ann.window();
    ann.click(window, from, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
}

#[tokio::test]
async fn a_claimed_grindstone_makes_and_pays_what_its_plugin_says() {
    hurry();
    let off = "[plugins.\"vanilla:crafting\"]\nenabled = false\n";
    let (_dir, instance, mut ann) = at_a_grindstone(&["iron_sword"], off).await;
    put_from(&mut ann, 31).await;
    assert_eq!(ann.screen().at(2), some("emerald", 1));
    let window = ann.window();
    ann.click(window, 2, 0, ContainerInput::Pickup).await;
    ann.until(|p| p.events.contains(&GROUND)).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().cursor, some("emerald", 1));
    assert_eq!((ann.screen().at(0), ann.screen().at(1)), (None, None));
    assert_eq!(ann.screen().at(2), None);
    paid(&instance, &mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_grindstone_takes_only_what_was_answered_and_uses_no_vanilla_rule() {
    hurry();
    let swords = ["iron_sword", "iron_sword"];
    let (_dir, instance, mut ann) = at_a_grindstone(&swords, "").await;
    put_from(&mut ann, 31).await;
    assert_eq!(ann.screen().at(2), some("emerald", 1));
    // Vanilla makes one sword of two; the plugin makes nothing of them.
    put_from(&mut ann, 32).await;
    assert_eq!(ann.screen().at(2), None);
    let window = ann.window();
    ann.click(window, 2, 0, ContainerInput::Pickup).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().cursor, None);
    assert_eq!(ann.screen().at(1), some("iron_sword", 1));
    // Without the second, a shift click takes the result once.
    ann.click(window, 1, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    assert_eq!((ann.screen().at(0), ann.screen().at(2)), (None, None));
    let emeralds = ann.screen().slots.iter().filter(|s| s.0 > 2);
    let emeralds = emeralds.filter(|s| Some(s.1) == some("emerald", 1));
    assert_eq!(emeralds.count(), 1, "{:?}", ann.screen());
    paid(&instance, &mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_grindstone_shows_nothing_when_the_call_fails() {
    hurry();
    let (_dir, instance, mut ann) = at_a_grindstone(&["golden_sword"], "").await;
    put_from(&mut ann, 31).await;
    assert_eq!(ann.screen().at(0), some("golden_sword", 1));
    assert_eq!(ann.screen().at(2), None);
    instance.shutdown().await;
}
