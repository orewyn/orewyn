//! The stations, the special recipes and the campfire: what a client sees at each
//! (milestone 0.2.2).

mod unclaimed;

use super::give_ann;
use crate::common;
use crate::common::clock::hurry;
use crate::common::recipes;
use crate::common::scene;
use crate::common::scene::start;

use super::{FLOOR, PLACED, place_and_open};
use common::building::{assert_blocks, item, joined, state_of, world};
use common::inventory::{Player, some};
use common::worlds::until;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Dropped, Seen, TestClient};

/// Ann with the items in the hotbar, in order, in survival.
async fn ann_with(instance: &Instance, items: &[&str]) -> Player {
    let mut ann = Player::new(joined(instance, "Ann").await);
    give_ann(instance, &mut ann, items).await;
    ann
}

#[tokio::test]
async fn a_stonecutter_cuts_the_chosen_recipe() {
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = ann_with(&instance, &["stonecutter", "stone 10"]).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    // The input, the result, 27 main slots, then the hotbar, whose second slot has the stone.
    ann.click(window, 30, 0, ContainerInput::QuickMove).await;
    ann.client.click_button(window, 0).await.unwrap();
    ann.until(|p| p.data.get(&0) == Some(&0) && p.screen().at(1).is_some())
        .await;
    ann.until_shows(&[(0, some("stone", 10))]).await;
    ann.click(window, 1, 0, ContainerInput::Pickup).await;
    ann.until(|p| p.screen().cursor.is_some()).await;
    ann.until_shows(&[(0, some("stone", 9))]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_smithing_table_trims_armour_once() {
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let items = [
        "smithing_table",
        "bolt_armor_trim_smithing_template 2",
        "iron_boots",
        "diamond 2",
    ];
    let mut ann = ann_with(&instance, &items).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    // Three inputs, the result and 27 main slots are before the hotbar.
    for from in [32, 33, 34] {
        ann.click(window, from, 0, ContainerInput::QuickMove).await;
    }
    ann.until_shows(&[(3, some("iron_boots", 1))]).await;
    let trimmed = ann.screen().components.iter().find(|c| c.0 == 3);
    assert!(
        trimmed.is_some_and(|c| c.1.contains("Trim")),
        "{:?}",
        ann.screen()
    );
    ann.click(window, 3, 0, ContainerInput::Pickup).await;
    let template = some("bolt_armor_trim_smithing_template", 1);
    ann.until_shows(&[(0, template), (1, None), (2, some("diamond", 1))])
        .await;
    // The same trim again makes nothing.
    ann.click(window, 1, 0, ContainerInput::Pickup).await;
    ann.until_shows(&[(1, some("iron_boots", 1)), (3, None)])
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn leather_armour_is_dyed_in_the_inventory_grid() {
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = ann_with(&instance, &["leather_chestplate", "red_dye"]).await;
    for (from, to) in [(36, 1), (37, 2)] {
        ann.pick(from).await;
        ann.pick(to).await;
    }
    ann.until(|p| p.own.at(0) == some("leather_chestplate", 1))
        .await;
    ann.pick(0).await;
    ann.until(|p| p.own.cursor == some("leather_chestplate", 1))
        .await;
    assert_eq!((ann.own.at(1), ann.own.at(2)), (None, None));
    instance.shutdown().await;
}

#[tokio::test]
async fn food_cooks_on_a_campfire_and_drops_when_it_is_done() {
    hurry();
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = ann_with(&instance, &["campfire", "beef"]).await;
    ann.use_on(FLOOR).await;
    ann.client.select_slot(1).await.unwrap();
    ann.use_on(PLACED).await;
    assert_eq!(ann.own.total(item("beef")), 0);
    ann.client.select_slot(8).await.unwrap();
    // 600 ticks, then it drops and Ann, who stands beside the fire, walks into it.
    let cooked = item("cooked_beef");
    let lies = |got: &[Seen]| {
        got.iter()
            .any(|s| matches!(s, Seen::Dropped(Dropped::Item(_, d)) if d.item == cooked))
    };
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(&mut ann.client, read, lies).await;
    assert!(lies(&got), "{got:?}");
    ann.take(got);
    scene::teleport(&instance, "Ann", [2.5, 63.5, 0.5]);
    ann.until(|p| p.own.total(cooked) == 1).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sneaking_player_keeps_two_chests_apart() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = ann_with(&instance, &["chest 2"]).await;
    ann.use_on([2, 62, 2]).await;
    ann.client.sneak(true).await.unwrap();
    ann.use_on([3, 62, 2]).await;
    assert_blocks(
        &ann.client,
        &[
            ([2, 63, 2], state_of("chest[facing=north,type=single]")),
            ([3, 63, 2], state_of("chest[facing=north,type=single]")),
        ],
    );
    instance.shutdown().await;
}
