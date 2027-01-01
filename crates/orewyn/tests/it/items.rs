//! The survival inventory: `give` and `clear`, clicks, creative slots, and items that survive a
//! restart (milestone 0.2.2).

use crate::common;
use crate::common::scene;

use common::building::{
    HOTBAR, assert_blocks, dig, item, joined, seen_until_ack, start, state, world,
};
use common::clock::ticks_pass;
use common::inventory::{Player, some};
use common::rcon::Rcon;
use common::worlds::join;
use orewyn::tools::testclient::Stack;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, InteractionHand, PlayerActionKind,
};

/// Waits until the inventory shows each of these slots so.
async fn owns(ann: &mut Player, slots: &[(usize, Option<Stack>)]) {
    let all = |p: &Player| slots.iter().all(|&(slot, want)| p.own.at(slot) == want);
    ann.until(all).await;
}

#[tokio::test]
async fn give_click_and_clear_and_the_items_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann stone 100");
    instance.command("give Ann iron_helmet");
    let given = [
        (36, some("stone", 64)),
        (37, some("stone", 36)),
        (38, some("iron_helmet", 1)),
    ];
    owns(&mut ann, &given).await;

    // Pick up a stack and put half of it elsewhere; shift the helmet onto the head.
    ann.pick(36).await;
    ann.click(0, 10, 1, ContainerInput::Pickup).await;
    ann.click(0, 11, 0, ContainerInput::Pickup).await;
    ann.click(0, 38, 0, ContainerInput::QuickMove).await;
    let moved = [
        (10, some("stone", 1)),
        (11, some("stone", 63)),
        (5, some("iron_helmet", 1)),
    ];
    owns(&mut ann, &moved).await;
    ann.until(|p| p.own.at(36).is_none() && p.own.cursor.is_none())
        .await;

    ann.client.select_slot(1).await.unwrap();
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    // Waiting for the chunks would read past the inventory that the join sends.
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    owns(&mut ann, &moved).await;
    let stone = item("stone");
    ann.until(|p| p.own.total(stone) == 100).await;

    instance.command("clear Ann stone 90");
    ann.until(|p| p.own.total(stone) == 10).await;
    instance.command("clear Ann");
    ann.until(|p| p.own.slots.is_empty()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn clear_with_a_count_of_zero_counts_and_takes_nothing() {
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let config = format!("{}{rcon}", world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());
    assert_eq!(
        admin.run("clear Ann stone 0").await,
        "No items were found on player Ann"
    );
    admin.run("give Ann stone 100").await;
    assert_eq!(
        admin.run("clear Ann stone 0").await,
        "Found 100 matching item(s) on player Ann"
    );
    // What a clear of zero took would be gone before this dirt comes.
    admin.run("give Ann dirt").await;
    let (stone, dirt) = (item("stone"), item("dirt"));
    ann.until(|p| p.own.total(dirt) == 1).await;
    assert_eq!(ann.own.total(stone), 100);
    instance.shutdown().await;
}

#[tokio::test]
async fn give_and_clear_sum_up_several_players() {
    let rcon = "[rcon]\nenabled = true\nport = 0\npassword = \"eight888\"\n";
    let config = format!("{}{rcon}", world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let _ann = Player::new(joined(&instance, "Ann").await);
    let _bob = Player::new(joined(&instance, "Bob").await);
    let mut admin = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(admin.login("eight888").await.unwrap());
    let said = [
        ("clear Ann stone", "No items were found on player Ann"),
        ("clear @a stone", "No items were found on 2 players"),
        ("clear @a stone 0", "No items were found on 2 players"),
        ("give Ann stone 3", "Gave 3 minecraft:stone to Ann"),
        ("clear @a stone 0", "Found 3 matching item(s) on 2 players"),
        ("clear @a", "Removed 3 item(s) from 2 players"),
        ("give @a stone 2", "Gave 2 minecraft:stone to 2 players"),
    ];
    for (command, answer) in said {
        assert_eq!(admin.run(command).await, answer, "{command}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn only_a_creative_client_makes_items() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client
        .set_creative_slot(HOTBAR, item("diamond"))
        .await
        .unwrap();
    // A click with a claimed item on an empty slot brings nothing either.
    ann.pick(HOTBAR).await;
    ann.click(0, 9, 2, ContainerInput::Clone).await;
    // Those are handled by the time that a use after them is acknowledged.
    ann.use_on([2, 62, 0]).await;
    ann.stays(300, |p| p.own.slots.is_empty() && p.own.cursor.is_none())
        .await;
    instance.shutdown().await;

    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client
        .set_creative_slot(HOTBAR, item("diamond"))
        .await
        .unwrap();
    ann.click(0, HOTBAR, 2, ContainerInput::Clone).await;
    let diamonds = some("diamond", 64);
    ann.until(|p| p.own.cursor == diamonds).await;
    owns(&mut ann, &[(36, some("diamond", 1))]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pickaxe_mines_stone_faster_than_a_hand_and_wears() {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let at = [2, 62, 0];
    for (sequence, broken) in [(1, false), (3, true)] {
        if broken {
            scene::give(&instance, "Ann", "iron_pickaxe", 1);
            let pickaxe = item("iron_pickaxe");
            ann.until(|p| p.own.total(pickaxe) == 1).await;
        }
        dig(
            &mut ann.client,
            PlayerActionKind::StartDestroyBlock,
            at,
            sequence,
        )
        .await;
        let got = seen_until_ack(&mut ann.client, sequence).await;
        ann.take(got);
        // An iron pickaxe needs 6 ticks for stone, a hand 105.
        ticks_pass(&instance, 30).await;
        dig(
            &mut ann.client,
            PlayerActionKind::StopDestroyBlock,
            at,
            sequence + 1,
        )
        .await;
        let got = seen_until_ack(&mut ann.client, sequence + 1).await;
        ann.take(got);
        let want = if broken { state("air") } else { state("stone") };
        ann.until(|p| p.client.block_at(2, 62, 0) == want).await;
        assert_blocks(&ann.client, &[(at, want)]);
    }
    ann.until(|p| p.own.at(36).map(|s| s.damage) == Some(1))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_right_click_wears_what_is_worn_and_swaps_it_with_what_was() {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    for given in ["iron_helmet", "diamond_helmet", "carved_pumpkin", "elytra"] {
        scene::give(&instance, "Ann", given, 1);
    }
    owns(&mut ann, &[(39, some("elytra", 1))]).await;

    right_click(&mut ann, 0, InteractionHand::MainHand).await;
    owns(&mut ann, &[(5, some("iron_helmet", 1)), (36, None)]).await;
    // The helmet that was worn comes back to the hand.
    right_click(&mut ann, 1, InteractionHand::MainHand).await;
    let worn = some("diamond_helmet", 1);
    owns(&mut ann, &[(5, worn), (37, some("iron_helmet", 1))]).await;
    // A pumpkin is worn only through the inventory screen.
    right_click(&mut ann, 2, InteractionHand::MainHand).await;
    // From the off hand too.
    ann.click(0, 39, 40, ContainerInput::Swap).await;
    right_click(&mut ann, 3, InteractionHand::OffHand).await;
    owns(&mut ann, &[(6, some("elytra", 1)), (45, None)]).await;
    // The click on the pumpkin was handled before this one, and left it where it was.
    let kept = [(38, some("carved_pumpkin", 1)), (5, worn)];
    assert_eq!(kept.map(|(slot, _)| ann.own.at(slot)), kept.map(|k| k.1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_right_click_in_creative_keeps_the_hand_when_nothing_was_worn() {
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    scene::give(&instance, "Ann", "elytra", 1);
    let elytra = some("elytra", 1);
    owns(&mut ann, &[(36, elytra)]).await;
    right_click(&mut ann, 0, InteractionHand::MainHand).await;
    owns(&mut ann, &[(6, elytra)]).await;
    ann.stays(400, |p| p.own.at(36) == elytra).await;
    instance.shutdown().await;
}

/// Uses what is in a hand, with a hotbar slot selected.
async fn right_click(player: &mut Player, hotbar: i16, hand: InteractionHand) {
    player.client.select_slot(hotbar).await.unwrap();
    player.client.use_item(hand, (0.0, 0.0), 1).await.unwrap();
}
