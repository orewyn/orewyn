//! Chests, the crafting grids and the furnace: what a client sees and what is kept
//! (milestone 0.2.2).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{assert_blocks, dig, item, joined, start, state_of, world};
use common::inventory::{Player, some};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, PlayerActionKind};

/// The top of the floor block under each placed block.
const FLOOR: [i32; 3] = [2, 62, 0];
const PLACED: [i32; 3] = [2, 63, 0];

async fn survivor(instance: &Instance, name: &str) -> Player {
    Player::new(joined(instance, name).await)
}

/// Gives Ann the items, places the first one on the floor at `FLOOR` and opens it with an
/// empty hand.
async fn place_and_open(instance: &Instance, ann: &mut Player, block: &str) {
    instance.command(&format!("give Ann {block}"));
    ann.wait(300).await;
    ann.use_on(FLOOR).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(PLACED).await;
}

#[tokio::test]
async fn two_players_on_one_chest_never_duplicate_and_it_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    instance.command("give Ann chest");
    instance.command("give Ann stone 10");
    ann.wait(300).await;
    ann.use_on(FLOOR).await;
    // Placing in survival uses the chest up.
    assert_eq!(ann.own.at(36), None);
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(PLACED).await;
    // `generic_9x3`, with the player's 36 slots below.
    assert_eq!(ann.opened.map(|o| o.1), Some(2));
    assert_eq!(ann.screen().size, 63);

    let mut bob = survivor(&instance, "Bob").await;
    bob.use_on(PLACED).await;
    // The stone is in the hotbar's second slot: 27 of the chest, 27 main, then the hotbar.
    ann.click(ann.window(), 55, 0, ContainerInput::QuickMove)
        .await;
    ann.wait(300).await;
    bob.wait(100).await;
    assert_eq!(ann.screen().at(0), some("stone", 10));
    assert_eq!(bob.screen().at(0), some("stone", 10));

    // Both take the same stack at once: one gets it.
    let (a, b) = (ann.window(), bob.window());
    ann.click(a, 0, 0, ContainerInput::Pickup).await;
    bob.click(b, 0, 0, ContainerInput::Pickup).await;
    ann.wait(500).await;
    bob.wait(200).await;
    let cursors = [ann.screen().cursor, bob.screen().cursor];
    assert_eq!(cursors.iter().flatten().count(), 1, "{cursors:?}");
    assert_eq!((ann.screen().at(0), bob.screen().at(0)), (None, None));
    let stone = item("stone");
    assert_eq!(ann.screen().total(stone) + bob.screen().total(stone), 10);

    // Back into the chest, and the screens close.
    let holder = if cursors[0].is_some() {
        &mut ann
    } else {
        &mut bob
    };
    let window = holder.window();
    holder.click(window, 3, 0, ContainerInput::Pickup).await;
    holder.wait(300).await;
    ann.close().await;
    drop((ann, bob));
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    ann.use_on(PLACED).await;
    assert_eq!(ann.screen().at(3), some("stone", 10));
    instance.shutdown().await;
}

#[tokio::test]
async fn two_chests_side_by_side_are_one_large_chest() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    instance.command("give Ann chest 2");
    ann.wait(300).await;
    ann.use_on([2, 62, 2]).await;
    ann.use_on([3, 62, 2]).await;
    assert_blocks(
        &ann.client,
        &[
            ([2, 63, 2], state_of("chest[facing=north,type=left]")),
            ([3, 63, 2], state_of("chest[facing=north,type=right]")),
        ],
    );
    ann.client.select_slot(8).await.unwrap();
    ann.use_on([3, 63, 2]).await;
    // `generic_9x6`.
    assert_eq!(ann.opened.map(|o| o.1), Some(5));
    assert_eq!(ann.screen().size, 90);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_crafts_planks_and_then_a_chest_at_a_table() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    instance.command("give Ann oak_log 2");
    ann.wait(300).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.wait(300).await;
    assert_eq!(ann.own.at(0), some("oak_planks", 4));
    // A shift click crafts both logs.
    ann.click(0, 0, 0, ContainerInput::QuickMove).await;
    ann.wait(300).await;
    assert_eq!((ann.own.at(0), ann.own.at(1)), (None, None));
    assert_eq!(ann.own.total(item("oak_planks")), 8);

    place_and_open(&instance, &mut ann, "crafting_table").await;
    assert_eq!(ann.opened.map(|o| o.1), Some(13));
    let window = ann.window();
    // The planks are in the last hotbar slot but one of the fill order: find them.
    let planks = ann
        .screen()
        .slots
        .iter()
        .find(|s| s.1.item == item("oak_planks"));
    let planks = i16::try_from(planks.unwrap().0).unwrap();
    ann.click(window, planks, 0, ContainerInput::Pickup).await;
    // A right drag puts one plank in each place around the middle of the grid.
    ann.click(window, -999, 4, ContainerInput::QuickCraft).await;
    for slot in [1, 2, 3, 4, 6, 7, 8, 9] {
        ann.click(window, slot, 5, ContainerInput::QuickCraft).await;
    }
    ann.click(window, -999, 6, ContainerInput::QuickCraft).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), some("chest", 1));
    ann.click(window, 0, 0, ContainerInput::Pickup).await;
    ann.wait(300).await;
    assert_eq!(ann.screen().cursor, some("chest", 1));
    assert_eq!(ann.screen().total(item("oak_planks")), 0);
    ann.close().await;
    assert_eq!(ann.own.total(item("chest")), 1);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_furnace_smelts_iron_and_keeps_it_over_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    instance.command("give Ann furnace");
    instance.command("give Ann raw_iron 2");
    instance.command("give Ann coal");
    ann.wait(300).await;
    ann.use_on(FLOOR).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(PLACED).await;
    assert_eq!(ann.opened.map(|o| o.1), Some(15));
    let window = ann.window();
    // The hotbar starts at slot 30: raw iron is its second slot, coal its third.
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    ann.wait(1_000).await;
    assert_blocks(
        &ann.client,
        &[(PLACED, state_of("furnace[facing=north,lit=true]"))],
    );
    // Burn time, its length, progress and the time of one item.
    assert_eq!(ann.data.get(&1), Some(&1600));
    assert_eq!(ann.data.get(&3), Some(&200));
    assert!(ann.data.get(&2).is_some_and(|c| *c > 0), "{:?}", ann.data);
    drop(ann);
    instance.shutdown().await;

    // The furnace goes on after the restart, with nobody looking.
    let instance = start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    ann.wait(11_000).await;
    ann.use_on(PLACED).await;
    assert_eq!(ann.screen().at(2), some("iron_ingot", 1));
    assert_eq!(ann.screen().at(0), some("raw_iron", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_filled_shulker_box_is_broken_and_placed_elsewhere_without_loss() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    instance.command("give Ann shulker_box");
    instance.command("give Ann stone 10");
    ann.wait(300).await;
    ann.use_on(FLOOR).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(PLACED).await;
    // The stone is in the hotbar's second slot, as in the chest above.
    ann.click(ann.window(), 55, 0, ContainerInput::QuickMove)
        .await;
    ann.wait(300).await;
    assert_eq!(ann.screen().at(0), some("stone", 10));
    ann.close().await;
    dig(
        &mut ann.client,
        PlayerActionKind::StartDestroyBlock,
        PLACED,
        9,
    )
    .await;
    ann.wait(300).await;
    assert_blocks(&ann.client, &[(PLACED, state_of("air"))]);
    // The box drops where it stood, out of reach until Ann steps closer.
    ann.client.move_to(1.5, 63.0, 0.5).await.unwrap();
    ann.wait(1_000).await;
    // The box with the stone takes the free slot that the stone left.
    assert_eq!(ann.own.at(37), some("shulker_box", 1));
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    ann.client.select_slot(1).await.unwrap();
    ann.use_on([3, 62, 2]).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on([3, 63, 2]).await;
    assert_eq!(ann.screen().at(0), some("stone", 10));
    instance.shutdown().await;
}
