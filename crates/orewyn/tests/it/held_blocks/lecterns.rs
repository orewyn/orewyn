//! Lecterns by hand: a book goes on with a use, everyone who reads it sees the same page, a
//! player who may build takes it, and a broken lectern drops it.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, PlayerActionKind};

use crate::common::building::{dig, item, joined, start, state_of, world};
use crate::common::inventory::Player;

const LECTERN: [i32; 3] = [1, 63, 1];
const NEXT: i32 = 2;
const PREVIOUS: i32 = 1;
const TAKE: i32 = 3;
const JUMP: i32 = 100;

const THREE_PAGES: &str = "setblock 1 63 1 lectern[has_book=true]{Book:{id:\"minecraft:writable_book\",\
    count:1,components:{\"minecraft:writable_book_content\":{pages:[\"a\",\"b\",\"c\"]}}}}";

async fn player(instance: &Instance, name: &str) -> Player {
    let mut player = Player::new(joined(instance, name).await);
    instance.command(&format!("gamemode survival {name}"));
    player.wait(600).await;
    player
}

fn books(player: &Player) -> i32 {
    let book = item("writable_book");
    let held = player.own.slots.iter().filter(|s| s.1.item == book);
    held.map(|s| s.1.count).sum()
}

fn shows(player: &Player, state: &str) -> bool {
    let [x, y, z] = LECTERN;
    player.client.block_at(x, y, z) == state_of(state)
}

/// Presses a button of the open screen.
async fn press(player: &mut Player, button: i32) {
    let window = player.window();
    player.client.click_button(window, button).await.unwrap();
    player.wait(400).await;
}

#[tokio::test]
async fn a_book_on_a_lectern_is_read_together_and_taken_by_a_builder() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = player(&instance, "Ann").await;
    let mut bob = player(&instance, "Bob").await;
    instance.command("setblock 1 63 1 lectern");
    instance.command("give Ann writable_book");
    ann.wait(600).await;

    ann.use_on(LECTERN).await;
    ann.until(|p| shows(p, "lectern[has_book=true]") && books(p) == 0)
        .await;

    instance.command("setblock 1 63 1 air");
    instance.command(THREE_PAGES);
    ann.wait(600).await;
    ann.use_on(LECTERN).await;
    bob.use_on(LECTERN).await;
    // The menu has the book and nothing of the player's.
    assert_eq!(ann.screen().size, 1, "{:?}", ann.screen());
    assert_eq!(ann.screen().total(item("writable_book")), 1);
    assert_eq!(ann.data.get(&0), Some(&0));

    for (button, page) in [(NEXT, 1), (JUMP + 9, 2), (PREVIOUS, 1)] {
        press(&mut ann, button).await;
        bob.until(|p| p.data.get(&0) == Some(&page)).await;
    }

    // Neither a click on the slot nor a player in adventure mode takes the book.
    let window = ann.window();
    ann.click(window, 0, 0, ContainerInput::Pickup).await;
    instance.command("gamemode adventure Ann");
    ann.wait(400).await;
    press(&mut ann, TAKE).await;
    assert!(shows(&ann, "lectern[has_book=true]"));
    assert_eq!(books(&ann), 0, "{:?}", ann.own);

    instance.command("gamemode survival Ann");
    ann.wait(400).await;
    press(&mut ann, TAKE).await;
    ann.until(|p| shows(p, "lectern") && books(p) == 1).await;

    // Broken, it drops its book.
    ann.opened = None;
    ann.wait(300).await;
    ann.use_on(LECTERN).await;
    ann.until(|p| books(p) == 0).await;
    instance.command("gamemode creative Ann");
    ann.wait(400).await;
    let started = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann.client, started, LECTERN, 90).await;
    ann.until(|p| shows(p, "air")).await;
    instance.command("gamemode survival Ann");
    instance.command("tp Ann 1.5 63.4 1.5");
    ann.until(|p| books(p) == 1).await;
    instance.shutdown().await;
}
