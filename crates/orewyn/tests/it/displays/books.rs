//! Books by hand: a book and quill is written and signed, the written book opens when it is
//! used, is copied on the crafting grid and survives a restart.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::VarInt;
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::play::serverbound::EditBook;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;

use crate::common::building::{joined, start, world};
use crate::common::inventory::{Player, some};
use crate::statistics::Screen;

const LECTERN: [i32; 3] = [1, 63, 1];

async fn setup(storage: Option<&std::path::Path>) -> (Instance, Player) {
    let instance = start(&world("survival", 0.5, storage), "stone").await;
    let ann = Player::new(joined(&instance, "Ann").await);
    (instance, ann)
}

/// Joins Ann again. A join consumes the first contents of her inventory, so she is given
/// something for the instance to send them once more.
async fn rejoin(instance: &Instance) -> Player {
    let mut ann = Player::new(joined(instance, "Ann").await);
    instance.command("give Ann stick");
    ann.until(|a| !a.own.slots.is_empty()).await;
    ann
}

async fn edit(player: &mut Player, pages: &[&str], title: Option<&str>) {
    let pages: Vec<_> = pages
        .iter()
        .map(|p| (*p).to_owned().try_into().unwrap())
        .collect();
    let packet = EditBook {
        slot: VarInt(0),
        pages: pages.try_into().unwrap(),
        title: title.map(|t| t.to_owned().try_into().unwrap()),
    };
    player.client.send_packet(&packet).await.unwrap();
}

/// What the components of a slot of the player's inventory say.
fn components(player: &Player, slot: usize) -> String {
    let found = player.own.components.iter().find(|c| c.0 == slot);
    found.map(|c| c.1.clone()).unwrap_or_default()
}

/// Uses the item in `hand` in the air, and returns the pages of each book that opens.
async fn read(player: &mut Player, hand: InteractionHand) -> Vec<Vec<String>> {
    player.client.use_item(hand, (0.0, 0.0), 99).await.unwrap();
    let seen = player.client.seen_for(Duration::from_millis(1000)).await;
    let books = seen.unwrap().into_iter().filter_map(|s| match s {
        Seen::WrittenBook(pages) => Some(pages),
        _ => None,
    });
    books.collect()
}

/// Gives Ann a book and quill, which she signs as "Mine" with two pages.
async fn sign(instance: &Instance, ann: &mut Player) {
    instance.command("give Ann writable_book");
    ann.until(|a| a.own.at(36) == some("writable_book", 1))
        .await;
    edit(ann, &["first", "second"], Some("Mine")).await;
    ann.until(|a| a.own.at(36) == some("written_book", 1)).await;
}

#[tokio::test]
async fn a_signed_book_opens_when_it_is_used_and_another_player_reads_it() {
    let (instance, mut ann) = setup(None).await;
    instance.command("give Ann writable_book");
    ann.until(|a| a.own.at(36) == some("writable_book", 1))
        .await;
    edit(&mut ann, &["draft"], None).await;
    ann.until(|a| components(a, 36).contains("draft")).await;
    // The client edits a book and quill by itself.
    assert!(read(&mut ann, InteractionHand::MainHand).await.is_empty());

    edit(&mut ann, &["first", "second"], Some("Mine")).await;
    ann.until(|a| a.own.at(36) == some("written_book", 1)).await;
    let signed = components(&ann, 36);
    assert!(
        signed.contains("Mine") && signed.contains("Ann"),
        "{signed}"
    );
    let books = read(&mut ann, InteractionHand::MainHand).await;
    assert_eq!(books.len(), 1, "{books:?}");
    assert!(books[0].concat().contains("second"), "{books:?}");
    assert!(read(&mut ann, InteractionHand::OffHand).await.is_empty());
    let stats = Screen::ask(&mut ann.client).await;
    assert_eq!(stats.item("used", "written_book"), Some(1));

    instance.command("gamemode spectator Ann");
    ann.wait(300).await;
    assert!(read(&mut ann, InteractionHand::MainHand).await.is_empty());
    instance.command("gamemode survival Ann");

    let mut bob = Player::new(joined(&instance, "Bob").await);
    instance.command("setblock 1 63 1 lectern");
    ann.wait(600).await;
    ann.use_on(LECTERN).await;
    ann.until(|a| a.own.at(36).is_none()).await;
    bob.use_on(LECTERN).await;
    bob.until(|b| b.open.is_some()).await;
    let shown = format!("{:?}", bob.screen().components);
    assert!(shown.contains("first") && shown.contains("Ann"), "{shown}");
    instance.shutdown().await;
}

/// Puts the book in window slot `source` and a new book and quill on the crafting grid,
/// and takes the copy, if there is one, into the slot `to`.
async fn copy(instance: &Instance, ann: &mut Player, source: i16, to: i16) {
    instance.command("give Ann writable_book");
    let blank = |a: &Player| (36..45).find(|s| a.own.at(*s) == some("writable_book", 1));
    ann.until(|a| blank(a).is_some()).await;
    let quill = i16::try_from(blank(ann).unwrap()).unwrap();
    for slot in [source, 1, quill, 2, 0, to] {
        ann.pick(slot).await;
    }
    ann.wait(500).await;
    // The source stays on the grid: it goes back to where it was.
    for slot in [1, source] {
        ann.pick(slot).await;
    }
    ann.wait(500).await;
}

#[tokio::test]
async fn copies_count_generations_and_a_copy_of_a_copy_cannot_be_copied() {
    let (instance, mut ann) = setup(None).await;
    sign(&instance, &mut ann).await;

    copy(&instance, &mut ann, 36, 40).await;
    ann.until(|a| a.own.at(40) == some("written_book", 1)).await;
    let first = components(&ann, 40);
    assert!(first.contains("generation: VarInt(1)"), "{first}");
    assert!(components(&ann, 36).contains("generation: VarInt(0)"));

    copy(&instance, &mut ann, 40, 41).await;
    ann.until(|a| a.own.at(41) == some("written_book", 1)).await;
    let second = components(&ann, 41);
    assert!(second.contains("generation: VarInt(2)"), "{second}");

    copy(&instance, &mut ann, 41, 42).await;
    assert_eq!(ann.own.at(42), None, "nothing comes of a copy of a copy");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_book_over_the_limits_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = setup(Some(dir.path())).await;
    instance.command("give Ann writable_book");
    ann.until(|a| a.own.at(36) == some("writable_book", 1))
        .await;
    // `edit_book` of slot 0 with no page and a title of 33 characters.
    let mut packet = vec![0x18, 0, 0, 1, 33];
    packet.extend([b'x'; 33]);
    ann.client.send_raw(&packet).await.unwrap();
    // Vanilla drops the connection of a client that sends it.
    let left = async {
        while ann
            .client
            .seen_for(Duration::from_millis(100))
            .await
            .is_ok()
        {}
    };
    tokio::time::timeout(Duration::from_secs(10), left)
        .await
        .unwrap();

    let mut back = rejoin(&instance).await;
    back.until(|a| a.own.at(36) == some("writable_book", 1))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_written_book_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = setup(Some(dir.path())).await;
    sign(&instance, &mut ann).await;
    instance.shutdown().await;

    let instance = start(&world("survival", 0.5, Some(dir.path())), "stone").await;
    let mut ann = rejoin(&instance).await;
    ann.until(|a| a.own.at(36) == some("written_book", 1)).await;
    let kept = components(&ann, 36);
    assert!(kept.contains("second") && kept.contains("Mine"), "{kept}");
    let books = read(&mut ann, InteractionHand::MainHand).await;
    assert!(books.concat().concat().contains("first"), "{books:?}");
    instance.shutdown().await;
}
