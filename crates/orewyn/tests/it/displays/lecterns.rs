//! Lecterns by hand: a book goes on with a use, is read and turned on the screen, leaves by
//! its button and drops with the block.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, PlayerActionKind};

use crate::common::building::{dig, item, joined, start, state_of, world};
use crate::common::inventory::Player;
use crate::statistics::Screen;

const LECTERN: [i32; 3] = [1, 63, 1];
const NEXT: i32 = 2;
const PREVIOUS: i32 = 1;
const TAKE: i32 = 3;
const TO_PAGE: i32 = 100;
/// A lectern with a book and quill of three pages.
const FILLED: &str = concat!(
    "setblock 1 63 1 lectern[has_book=true]{Book:{id:\"minecraft:writable_book\",count:1,",
    "components:{\"minecraft:writable_book_content\":{pages:[\"a\",\"b\",\"c\"]}}}}"
);

/// How many books and quills Ann carries.
fn books(ann: &Player) -> i32 {
    let book = item("writable_book");
    let held = ann.own.slots.iter().filter(|s| s.1.item == book);
    held.map(|s| s.1.count).sum()
}

fn shows(ann: &Player, state: &str) -> bool {
    let [x, y, z] = LECTERN;
    ann.client.block_at(x, y, z) == state_of(state)
}

async fn press(ann: &mut Player, button: i32) {
    let window = ann.window();
    ann.client.click_button(window, button).await.unwrap();
}

async fn setup(storage: Option<&std::path::Path>) -> (Instance, Player) {
    let instance = start(&world("survival", 0.5, storage), "stone").await;
    let ann = Player::new(joined(&instance, "Ann").await);
    (instance, ann)
}

#[tokio::test]
async fn a_book_goes_onto_a_lectern_by_hand_and_comes_back() {
    let (instance, mut ann) = setup(None).await;
    instance.command("setblock 1 63 1 lectern");
    instance.command("give Ann writable_book");
    ann.wait(600).await;

    ann.use_on(LECTERN).await;
    ann.until(|ann| shows(ann, "lectern[has_book=true]")).await;
    ann.until(|ann| books(ann) == 0).await;
    assert!(ann.opened.is_none(), "placing the book opens nothing");

    ann.use_on(LECTERN).await;
    ann.until(|ann| ann.open.is_some()).await;
    assert_eq!(ann.screen().slots.len(), 1, "{:?}", ann.screen());
    // No click moves the book.
    let window = ann.window();
    ann.click(window, 0, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    assert_eq!(books(&ann), 0);

    press(&mut ann, TAKE).await;
    ann.until(|ann| books(ann) == 1).await;
    ann.until(|ann| shows(ann, "lectern")).await;
    let stats = Screen::ask(&mut ann.client).await;
    assert_eq!(stats.custom("interact_with_lectern"), Some(1));
    instance.shutdown().await;
}

/// A screen that stayed open through the switch to spectator takes no book (#1944).
#[tokio::test]
async fn a_spectator_takes_no_book_from_a_lectern() {
    let (instance, mut ann) = setup(None).await;
    instance.command(FILLED);
    ann.wait(600).await;
    ann.use_on(LECTERN).await;
    ann.until(|ann| ann.open.is_some()).await;
    instance.command("gamemode spectator Ann");
    ann.wait(300).await;

    press(&mut ann, TAKE).await;
    ann.wait(500).await;
    assert_eq!(books(&ann), 0);
    assert!(shows(&ann, "lectern[has_book=true]"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lectern_keeps_its_page_over_a_restart_and_drops_its_book_when_broken() {
    let folder = tempfile::tempdir().unwrap();
    let world = folder.path().join("world");
    let (instance, mut ann) = setup(Some(&world)).await;
    instance.command(FILLED);
    ann.wait(600).await;
    ann.use_on(LECTERN).await;
    ann.until(|ann| ann.data.get(&0) == Some(&0)).await;

    // A turned page is told to the screen, and pages end at both covers.
    press(&mut ann, NEXT).await;
    ann.until(|ann| ann.data.get(&0) == Some(&1)).await;
    press(&mut ann, TO_PAGE + 9).await;
    ann.until(|ann| ann.data.get(&0) == Some(&2)).await;
    press(&mut ann, PREVIOUS).await;
    ann.until(|ann| ann.data.get(&0) == Some(&1)).await;
    instance.shutdown().await;

    let (instance, mut ann) = setup(Some(&world)).await;
    ann.use_on(LECTERN).await;
    ann.until(|ann| ann.data.get(&0) == Some(&1)).await;
    ann.close().await;
    instance.command("gamemode creative Ann");
    ann.wait(400).await;
    let started = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann.client, started, LECTERN, 90).await;
    // The dig is handled before the game mode changes again.
    ann.until(|ann| shows(ann, "air")).await;
    instance.command("gamemode survival Ann");
    instance.command("tp Ann 1.5 63.4 1.5");
    ann.until(|ann| books(ann) == 1).await;
    instance.shutdown().await;
}
