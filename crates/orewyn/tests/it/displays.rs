//! Shelves, chiseled bookshelves, decorated pots and flower pots: what goes in by hand comes
//! out again, stays over a restart, moves through hoppers and drops with the block.

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, ContainerInput, PlayerActionKind,
};
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{HOTBAR, dig, item, joined, registry_id, start, state_of, world};
use crate::common::inventory::Player;
use crate::common::worlds::until;

mod book_text;
pub(crate) mod books;
mod lecterns;

/// The blocks, within reach of where Ann stands.
const SHELF: [i32; 3] = [1, 63, 1];
const BOOKS: [i32; 3] = [-1, 63, 1];
const POT: [i32; 3] = [1, 63, -1];

async fn ann(instance: &Instance) -> Player {
    let ann = Player::new(joined(instance, "Ann").await);
    instance.command("gamemode survival Ann");
    ann
}

/// Puts `count` of `name` into a hotbar slot and holds that slot.
async fn hold(instance: &Instance, ann: &mut Player, slot: i16, name: &str, count: i32) {
    instance.command("gamemode creative Ann");
    ann.until(|a| a.heard.mode == Some(1)).await;
    ann.client
        .set_creative_stack(HOTBAR + slot, item(name), count, Vec::new())
        .await
        .unwrap();
    // The stack is in the slot before the game mode changes back.
    ann.synced().await;
    instance.command("gamemode survival Ann");
    ann.until(|a| a.heard.mode == Some(0)).await;
    ann.client.select_slot(slot).await.unwrap();
}

/// How many of `name` Ann carries.
fn carries(ann: &Player, name: &str) -> i32 {
    let held = ann.own.slots.iter().filter(|s| s.1.item == item(name));
    held.map(|s| s.1.count).sum()
}

fn block(ann: &Player, [x, y, z]: [i32; 3]) -> Option<u32> {
    ann.client.block_at(x, y, z)
}

/// A click on the north face at `height`, in its middle column.
async fn front(ann: &mut Player, at: [i32; 3], height: f32) {
    ann.use_side(at, BlockFace::North, height).await;
    ann.synced().await;
}

#[tokio::test]
async fn what_shelves_bookshelves_and_pots_hold_stays_over_a_restart_and_comes_out() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut first = ann(&instance).await;
    instance.command("setblock 1 63 1 oak_shelf");
    instance.command("setblock -1 63 1 chiseled_bookshelf");
    instance.command("setblock 1 63 -1 decorated_pot");
    hold(&instance, &mut first, 0, "emerald", 3).await;
    front(&mut first, SHELF, 0.5).await;
    hold(&instance, &mut first, 1, "book", 2).await;
    front(&mut first, BOOKS, 0.75).await;
    hold(&instance, &mut first, 2, "diamond", 2).await;
    first.use_on(POT).await;
    first.use_on(POT).await;
    first.synced().await;
    assert_eq!(carries(&first, "emerald"), 0, "{:?}", first.own);
    assert_eq!(carries(&first, "book"), 1);
    assert_eq!(carries(&first, "diamond"), 0);
    let filled = state_of("chiseled_bookshelf[slot_1_occupied=true]");
    assert_eq!(block(&first, BOOKS), filled);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = ann(&instance).await;
    assert_eq!(block(&ann, BOOKS), filled);
    ann.client.select_slot(0).await.unwrap();
    front(&mut ann, SHELF, 0.5).await;
    assert_eq!(carries(&ann, "emerald"), 3, "{:?}", ann.own);
    front(&mut ann, BOOKS, 0.75).await;
    assert_eq!(carries(&ann, "book"), 2, "{:?}", ann.own);
    assert_eq!(block(&ann, BOOKS), state_of("chiseled_bookshelf"));
    // A hand breaks the pot whole: it drops with what it held.
    ann.client.select_slot(8).await.unwrap();
    let start_digging = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann.client, start_digging, POT, 90).await;
    ann.synced().await;
    instance.command("tp Ann 1.5 63.0 -0.5");
    ann.until(|a| carries(a, "diamond") == 2 && carries(a, "decorated_pot") == 1)
        .await;
    assert_eq!(carries(&ann, "diamond"), 2, "{:?}", ann.own);
    assert_eq!(carries(&ann, "decorated_pot"), 1, "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_click_takes_the_plant_out_of_a_flower_pot() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    instance.command("setblock 1 63 1 potted_poppy");
    ann.until(|a| block(a, SHELF) == state_of("potted_poppy"))
        .await;
    ann.use_on(SHELF).await;
    ann.until(|a| block(a, SHELF) == state_of("flower_pot") && carries(a, "poppy") == 1)
        .await;
    assert_eq!(block(&ann, SHELF), state_of("flower_pot"));
    assert_eq!(carries(&ann, "poppy"), 1, "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_powered_shelf_swaps_the_right_of_the_hotbar() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    instance.command("setblock 1 63 1 oak_shelf");
    instance.command("setblock 1 63 2 redstone_block");
    ann.until(|a| block(a, SHELF) == state_of("oak_shelf[powered=true]"))
        .await;
    hold(&instance, &mut ann, 6, "emerald", 3).await;
    hold(&instance, &mut ann, 8, "diamond", 2).await;
    front(&mut ann, SHELF, 0.5).await;
    assert_eq!(carries(&ann, "emerald"), 0, "{:?}", ann.own);
    assert_eq!(carries(&ann, "diamond"), 0);
    front(&mut ann, SHELF, 0.5).await;
    ann.until(|a| carries(a, "emerald") == 3 && carries(a, "diamond") == 2)
        .await;
    assert_eq!(carries(&ann, "emerald"), 3, "{:?}", ann.own);
    assert_eq!(carries(&ann, "diamond"), 2);
    instance.shutdown().await;
}

/// Moves what Ann holds in her first slot into the block with a screen at `at`.
async fn stow(ann: &mut Player, at: [i32; 3], first_hotbar_slot: i16) {
    ann.use_on(at).await;
    ann.until(|a| a.open.is_some()).await;
    let window = ann.window();
    ann.click(window, first_hotbar_slot, 0, ContainerInput::QuickMove)
        .await;
    ann.close().await;
    ann.synced().await;
}

#[tokio::test]
async fn a_hopper_shelves_books_and_an_arrow_shatters_a_pot() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    instance.command("setblock -1 63 1 chiseled_bookshelf");
    instance.command("setblock -1 64 1 hopper");
    hold(&instance, &mut ann, 0, "book", 2).await;
    // The hotbar of a hopper's screen comes after its 5 slots and the 27 above.
    stow(&mut ann, [-1, 64, 1], 32).await;
    let shelved = state_of("chiseled_bookshelf[slot_0_occupied=true,slot_1_occupied=true]");
    ann.until(|a| block(a, BOOKS) == shelved).await;

    instance.command("setblock 2 63 -1 dispenser[facing=west]");
    instance.command("setblock 1 63 -1 decorated_pot");
    hold(&instance, &mut ann, 0, "arrow", 1).await;
    stow(&mut ann, [2, 63, -1], 36).await;
    instance.command("setblock 3 63 -1 redstone_block");
    ann.until(|a| block(a, POT) == state_of("air")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pot_wobbles_when_it_takes_an_item_and_when_it_does_not() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    instance.command("setblock 1 63 -1 decorated_pot");
    hold(&instance, &mut ann, 0, "emerald", 3).await;
    let pot = registry_id("block", "decorated_pot");
    let wobble = |style| Seen::BlockEvent((POT[0], POT[1], POT[2]), 1, style, pot);
    let click = async |ann: &mut Player, sequence, want: Seen| {
        ann.client
            .use_item_on(POT, BlockFace::Up, sequence)
            .await
            .unwrap();
        let read = async |c: &mut TestClient, time| c.seen_for(time).await;
        let got = until(&mut ann.client, read, |got| got.contains(&want)).await;
        assert!(got.contains(&want), "{got:?}");
    };
    // A stack goes in.
    click(&mut ann, 1, wobble(0)).await;
    // An empty hand does not.
    ann.client.select_slot(1).await.unwrap();
    click(&mut ann, 2, wobble(1)).await;
    instance.shutdown().await;
}
