//! Chests, the crafting grids and the furnace: what a client sees and what is kept
//! (milestone 0.2.2).

use crate::common::recipes;
use crate::common;
use crate::common::clock::hurry;

use super::{FLOOR, PLACED, survivor};
use super::{collect, place_and_open};
use common::building::{assert_blocks, dig, item, state_of, world};
use common::inventory::{Player, some};
use common::scene;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, PlayerActionKind};

#[tokio::test]
async fn two_players_on_one_chest_never_duplicate_and_it_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = scene::start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    scene::give(&instance, "Ann", "chest", 1);
    scene::give(&instance, "Ann", "stone", 10);
    ann.until(|p| p.own.at(36) == some("chest", 1) && p.own.at(37) == some("stone", 10))
        .await;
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
    ann.until_shows(&[(0, some("stone", 10))]).await;
    bob.until_shows(&[(0, some("stone", 10))]).await;

    // Both take the same stack at once: one gets it.
    let (a, b) = (ann.window(), bob.window());
    ann.click(a, 0, 0, ContainerInput::Pickup).await;
    bob.click(b, 0, 0, ContainerInput::Pickup).await;
    ann.until(|p| p.shows(&[(0, None)])).await;
    bob.until(|p| p.shows(&[(0, None)])).await;
    let taken = |p: &Player| p.screen().cursor.is_some();
    let held = [taken(&ann), taken(&bob)];
    // Nobody gets a second stack from the click that came too late.
    ann.stays(500, |p| p.shows(&[(0, None)]) && taken(p) == held[0])
        .await;
    bob.stays(200, |p| p.shows(&[(0, None)]) && taken(p) == held[1])
        .await;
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
    holder.until_shows(&[(3, some("stone", 10))]).await;
    ann.close().await;
    drop((ann, bob));
    instance.shutdown().await;

    let instance = scene::start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    ann.use_on(PLACED).await;
    assert_eq!(ann.screen().at(3), some("stone", 10));
    instance.shutdown().await;
}

#[tokio::test]
async fn two_chests_side_by_side_are_one_large_chest() {
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    scene::give(&instance, "Ann", "chest", 2);
    ann.until(|p| p.own.at(36) == some("chest", 2)).await;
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
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = scene::start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    scene::give(&instance, "Ann", "oak_log", 2);
    ann.until(|p| p.own.at(36) == some("oak_log", 2)).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(0) == some("oak_planks", 4)).await;
    // A shift click crafts both logs.
    ann.click(0, 0, 0, ContainerInput::QuickMove).await;
    ann.until(|p| {
        let grid = (p.own.at(0), p.own.at(1));
        grid == (None, None) && p.own.total(item("oak_planks")) == 8
    })
    .await;

    scene::give(&instance, "Ann", "crafting_table", 1);
    ann.until(|p| p.own.at(36) == some("crafting_table", 1))
        .await;
    place_and_open(&mut ann).await;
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
    ann.until_shows(&[(0, some("chest", 1))]).await;
    ann.click(window, 0, 0, ContainerInput::Pickup).await;
    ann.until(|p| {
        let screen = p.screen();
        screen.cursor == some("chest", 1) && screen.total(item("oak_planks")) == 0
    })
    .await;
    ann.close().await;
    assert_eq!(ann.own.total(item("chest")), 1);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_furnace_smelts_iron_and_keeps_it_over_a_restart() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    recipes::pack(&dir.path().join("world"));
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = scene::start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    scene::give(&instance, "Ann", "furnace", 1);
    scene::give(&instance, "Ann", "raw_iron", 8);
    scene::give(&instance, "Ann", "coal", 1);
    ann.until(|p| p.own.at(36) == some("furnace", 1) && p.own.at(38) == some("coal", 1))
        .await;
    place_and_open(&mut ann).await;
    assert_eq!(ann.opened.map(|o| o.1), Some(15));
    let window = ann.window();
    // The hotbar starts at slot 30: raw iron is its second slot, coal its third.
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    // Burn time, its length, progress and the time of one item.
    let lit = state_of("furnace[facing=north,lit=true]");
    let [x, y, z] = PLACED;
    ann.until(|p| {
        let cooks = p.data.get(&2).is_some_and(|c| *c > 0);
        let timers = (p.data.get(&1), p.data.get(&3)) == (Some(&1600), Some(&200));
        p.client.block_at(x, y, z) == lit && cooks && timers
    })
    .await;
    assert_blocks(
        &ann.client,
        &[(PLACED, state_of("furnace[facing=north,lit=true]"))],
    );
    drop(ann);
    instance.shutdown().await;

    // The furnace goes on after the restart, with nobody looking.
    let instance = scene::start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    // The time of one item and a little more, in ticks of the game.
    let cooked = instance.kernel_stats().ticks() + 220;
    ann.until(|_| instance.kernel_stats().ticks() >= cooked)
        .await;
    ann.use_on(PLACED).await;
    // The clock runs between the waits too, so how many are done depends on how long the
    // test takes: at least one, and none is lost.
    let count = |item| ann.screen().total(item);
    assert!(count(item("iron_ingot")) >= 1, "{:?}", ann.screen());
    assert_eq!(count(item("iron_ingot")) + count(item("raw_iron")), 8);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_filled_shulker_box_is_broken_and_placed_elsewhere_without_loss() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = scene::start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    scene::give(&instance, "Ann", "shulker_box", 1);
    scene::give(&instance, "Ann", "stone", 10);
    ann.until(|p| p.own.at(36) == some("shulker_box", 1) && p.own.at(37) == some("stone", 10))
        .await;
    place_and_open(&mut ann).await;
    // The stone is in the hotbar's second slot, as in the chest above.
    ann.click(ann.window(), 55, 0, ContainerInput::QuickMove)
        .await;
    ann.until_shows(&[(0, some("stone", 10))]).await;
    ann.close().await;
    dig(
        &mut ann.client,
        PlayerActionKind::StartDestroyBlock,
        PLACED,
        9,
    )
    .await;
    let [x, y, z] = PLACED;
    ann.until(|p| p.client.block_at(x, y, z) == state_of("air"))
        .await;
    // The box with the stone takes the free slot that the stone left.
    collect(&mut ann, |ann| ann.own.at(37) == some("shulker_box", 1)).await;
    drop(ann);
    instance.shutdown().await;

    let instance = scene::start(&config, "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    ann.client.select_slot(1).await.unwrap();
    ann.use_on([3, 62, 2]).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on([3, 63, 2]).await;
    assert_eq!(ann.screen().at(0), some("stone", 10));
    instance.shutdown().await;
}
