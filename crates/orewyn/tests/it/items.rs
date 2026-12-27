//! The survival inventory: `give` and `clear`, clicks, creative slots, and items that survive a
//! restart (milestone 0.2.2).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{HOTBAR, assert_blocks, dig, item, joined, start, state, world};
use common::inventory::{Player, some};
use common::rcon::Rcon;
use common::worlds::join;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, InteractionHand, PlayerActionKind,
};

#[tokio::test]
async fn give_click_and_clear_and_the_items_survive_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann stone 100");
    instance.command("give Ann iron_helmet");
    ann.wait(500).await;
    assert_eq!(ann.own.at(36), some("stone", 64));
    assert_eq!(ann.own.at(37), some("stone", 36));
    assert_eq!(ann.own.at(38), some("iron_helmet", 1));

    // Pick up a stack and put half of it elsewhere; shift the helmet onto the head.
    ann.pick(36).await;
    ann.click(0, 10, 1, ContainerInput::Pickup).await;
    ann.click(0, 11, 0, ContainerInput::Pickup).await;
    ann.click(0, 38, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    assert_eq!(ann.own.at(10), some("stone", 1));
    assert_eq!(ann.own.at(11), some("stone", 63));
    assert_eq!(ann.own.at(5), some("iron_helmet", 1));
    assert_eq!((ann.own.at(36), ann.own.cursor), (None, None));

    ann.client.select_slot(1).await.unwrap();
    ann.wait(200).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    // Waiting for the chunks would read past the inventory that the join sends.
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    ann.wait(3_000).await;
    assert_eq!(ann.own.at(10), some("stone", 1));
    assert_eq!(ann.own.at(11), some("stone", 63));
    assert_eq!(ann.own.at(5), some("iron_helmet", 1));
    assert_eq!(ann.own.total(item("stone")), 100);

    instance.command("clear Ann stone 90");
    ann.wait(300).await;
    assert_eq!(ann.own.total(item("stone")), 10);
    instance.command("clear Ann");
    ann.wait(300).await;
    assert_eq!(ann.own.slots, []);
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
    ann.wait(400).await;
    assert_eq!(ann.own.total(item("stone")), 100);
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
    ann.wait(400).await;
    assert_eq!((ann.own.slots.len(), ann.own.cursor), (0, None));
    instance.shutdown().await;

    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client
        .set_creative_slot(HOTBAR, item("diamond"))
        .await
        .unwrap();
    ann.click(0, HOTBAR, 2, ContainerInput::Clone).await;
    ann.wait(400).await;
    assert_eq!(ann.own.cursor, some("diamond", 64));
    assert_eq!(ann.own.at(36), some("diamond", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pickaxe_mines_stone_faster_than_a_hand_and_wears() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let at = [2, 62, 0];
    for (sequence, broken) in [(1, false), (3, true)] {
        if broken {
            instance.command("give Ann iron_pickaxe");
            ann.wait(300).await;
        }
        dig(
            &mut ann.client,
            PlayerActionKind::StartDestroyBlock,
            at,
            sequence,
        )
        .await;
        // A second and a half: an iron pickaxe needs 6 ticks for stone, a hand 105, and a
        // busy machine ticks late.
        ann.wait(1_500).await;
        dig(
            &mut ann.client,
            PlayerActionKind::StopDestroyBlock,
            at,
            sequence + 1,
        )
        .await;
        ann.wait(500).await;
        let want = if broken { state("air") } else { state("stone") };
        assert_blocks(&ann.client, &[(at, want)]);
    }
    assert_eq!(ann.own.at(36).map(|s| s.damage), Some(1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_right_click_wears_what_is_worn_and_swaps_it_with_what_was() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    for given in ["iron_helmet", "diamond_helmet", "carved_pumpkin", "elytra"] {
        instance.command(&format!("give Ann {given}"));
    }
    ann.wait(500).await;

    right_click(&mut ann, 0, InteractionHand::MainHand).await;
    assert_eq!(
        (ann.own.at(5), ann.own.at(36)),
        (some("iron_helmet", 1), None)
    );
    // The helmet that was worn comes back to the hand.
    right_click(&mut ann, 1, InteractionHand::MainHand).await;
    assert_eq!(ann.own.at(5), some("diamond_helmet", 1));
    assert_eq!(ann.own.at(37), some("iron_helmet", 1));
    // A pumpkin is worn only through the inventory screen.
    right_click(&mut ann, 2, InteractionHand::MainHand).await;
    assert_eq!(ann.own.at(38), some("carved_pumpkin", 1));
    // From the off hand too.
    ann.click(0, 39, 40, ContainerInput::Swap).await;
    right_click(&mut ann, 3, InteractionHand::OffHand).await;
    assert_eq!((ann.own.at(6), ann.own.at(45)), (some("elytra", 1), None));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_right_click_in_creative_keeps_the_hand_when_nothing_was_worn() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann elytra");
    ann.wait(500).await;
    right_click(&mut ann, 0, InteractionHand::MainHand).await;
    assert_eq!(ann.own.at(6), some("elytra", 1));
    assert_eq!(ann.own.at(36), some("elytra", 1));
    instance.shutdown().await;
}

/// Uses what is in a hand, with a hotbar slot selected.
async fn right_click(player: &mut Player, hotbar: i16, hand: InteractionHand) {
    player.client.select_slot(hotbar).await.unwrap();
    player.client.use_item(hand, (0.0, 0.0), 1).await.unwrap();
    player.wait(400).await;
}
