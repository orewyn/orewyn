//! Bundles: filling one by clicks, scrolling in it, emptying it by use and what a destroyed
//! one leaves (#1335).

use crate::common::scene;
use crate::common::scene::start;
use std::time::Duration;

use crate::common;

use common::building::{dig, item, joined, world};
use common::inventory::{Player, some};
use common::movement::PATIENCE;
use common::worlds::nothing_for;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, InteractionHand, PlayerActionKind,
};
use orewyn::tools::testclient::{Dropped, Seen, Stack};
use orewyn_model::clock::{Clock, SystemClock};

/// A survival player with the items in its hotbar, from slot 36.
async fn with_items(instance: &Instance, items: &[&str]) -> Player {
    let mut ann = Player::new(joined(instance, "Ann").await);
    for give in items {
        scene::stack(instance, "Ann", give);
    }
    let hotbar = 36..36 + items.len();
    ann.until(|p| hotbar.clone().all(|slot| p.own.at(slot).is_some()))
        .await;
    ann
}

/// What the client was told a slot holds inside, as debug text.
fn inside(ann: &Player, slot: usize) -> String {
    let found = ann.own.components.iter().find(|c| c.0 == slot);
    found.map_or_else(String::new, |c| c.1.clone())
}

async fn click(ann: &mut Player, slot: i16, button: i8) {
    ann.click_shown(0, slot, button, ContainerInput::Pickup)
        .await;
}

/// Puts the stacks of the slots into the bundle in slot 36, which is empty at the end of it.
async fn fill(ann: &mut Player, slots: &[i16]) {
    click(ann, 36, 0).await;
    for &slot in slots {
        click(ann, slot, 0).await;
    }
    click(ann, 36, 0).await;
}

/// The stacks that appear on the ground until `done` holds.
async fn dropped(ann: &mut Player, done: impl Fn(&Player, &[Stack]) -> bool) -> Vec<Stack> {
    let deadline = SystemClock.now() + PATIENCE;
    let mut stacks = Vec::new();
    while !done(ann, &stacks) {
        assert!(SystemClock.now() < deadline, "{stacks:?} {:?}", ann.own);
        let arrived = ann.client.seen_for(Duration::from_millis(100)).await;
        for event in arrived.unwrap() {
            match event {
                Seen::Dropped(Dropped::Item(_, stack)) => stacks.push(stack),
                Seen::Screen(screen) if screen.window == 0 => ann.own = screen,
                _ => {}
            }
        }
    }
    stacks
}

#[tokio::test]
async fn a_bundle_fills_by_weight_and_gives_back_the_stack_that_was_scrolled_to() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = with_items(
        &instance,
        &["bundle", "stone 40", "ender_pearl 16", "shulker_box"],
    )
    .await;
    // 40 stone leave room for 6 pearls, which stack to 16, and then nothing fits.
    fill(&mut ann, &[37, 38, 39]).await;
    assert_eq!(ann.own.at(37), None);
    assert_eq!(ann.own.at(38), some("ender_pearl", 10));
    assert_eq!(ann.own.at(39), some("shulker_box", 1));
    assert!(inside(&ann, 36).contains("BundleContents"), "{:?}", ann.own);

    // The pearls went in last, so the stone is the second stack.
    ann.client.select_in_bundle(36, 1).await.unwrap();
    click(&mut ann, 36, 1).await;
    assert_eq!(ann.own.cursor, some("stone", 40));
    click(&mut ann, 37, 0).await;
    // With no pick, a right click takes the first stack.
    click(&mut ann, 36, 1).await;
    assert_eq!(ann.own.cursor, some("ender_pearl", 6));
    // A stack on the cursor goes in with a left click on the bundle.
    click(&mut ann, 36, 0).await;
    assert_eq!(ann.own.cursor, None);
    // The bundle on the cursor puts a stack on an empty slot with a right click.
    click(&mut ann, 36, 0).await;
    click(&mut ann, 40, 1).await;
    assert_eq!(ann.own.at(40), some("ender_pearl", 6));
    click(&mut ann, 36, 0).await;
    assert_eq!(inside(&ann, 36), "", "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bundle_in_a_bundle_weighs_a_sixteenth_and_what_it_holds() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = with_items(&instance, &["bundle", "bundle", "stone 32"]).await;
    // The second bundle takes the stone, and then goes into the first.
    click(&mut ann, 37, 0).await;
    click(&mut ann, 38, 0).await;
    click(&mut ann, 37, 0).await;
    fill(&mut ann, &[37]).await;
    scene::give(&instance, "Ann", "stone", 64);
    ann.until(|p| p.own.at(37) == some("stone", 64)).await;
    fill(&mut ann, &[37]).await;
    // 64 - 4 - 32 stone still fit.
    assert_eq!(ann.own.at(37), some("stone", 36), "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn using_a_bundle_throws_out_one_stack_and_holding_on_empties_it() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = with_items(&instance, &["bundle", "stone 10", "egg 5"]).await;
    fill(&mut ann, &[37, 38]).await;
    ann.client.select_slot(0).await.unwrap();

    // A short use: one stack, the one that went in last.
    let full = inside(&ann, 36);
    ann.client
        .use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    ann.client.release_use_item(2).await.unwrap();
    let out = dropped(&mut ann, |p, out| !out.is_empty() && inside(p, 36) != full).await;
    assert_eq!(out.first().copied(), some("egg", 5), "{out:?}");
    let egg = item("egg");
    assert!(out.iter().all(|s| s.item == egg), "{out:?}");
    // Nothing else follows the eggs.
    nothing_for(
        &mut ann.client,
        1000,
        |s| matches!(s, Seen::Dropped(Dropped::Item(_, stack)) if stack.item != egg),
    )
    .await;
    assert!(inside(&ann, 36).contains("BundleContents"));

    ann.client
        .use_item(InteractionHand::MainHand, (0.0, 0.0), 3)
        .await
        .unwrap();
    let stone = some("stone", 10).unwrap();
    let out = dropped(&mut ann, |p, out| {
        out.contains(&stone) && inside(p, 36).is_empty()
    })
    .await;
    assert!(out.contains(&stone), "{out:?}");
    assert_eq!(inside(&ann, 36), "", "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_struck_bundle_leaves_what_it_held() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = with_items(&instance, &["bundle", "stone 10"]).await;
    fill(&mut ann, &[37]).await;
    ann.client.select_slot(0).await.unwrap();
    dig(&mut ann.client, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
    // The bundle lies on the ground, within reach of the lightning.
    let bundle = item("bundle");
    dropped(&mut ann, |_, out| out.iter().any(|s| s.item == bundle)).await;
    scene::summon(&instance, "lightning_bolt", [0.5, 63.0, 2.5], "");
    let stone = some("stone", 10).unwrap();
    let out = dropped(&mut ann, |_, out| out.contains(&stone)).await;
    assert!(out.contains(&stone), "{out:?}");
    instance.shutdown().await;
}
