//! Books, lecterns and enchanting tables.

use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::play::serverbound::EditBook;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{CHANGE, FLOOR, SEE, STOP, ann_with, shows, start, told};
use crate::common::building::{item, joined};
use crate::common::inventory::{Player, some};
use crate::common::plugins;
use crate::common::worlds::join;
use crate::containers::enchanting::set_experience;

const LECTERN: [i32; 3] = [1, 63, 1];
const TABLE: [i32; 3] = [2, 63, 0];

/// Ann writes one page into the book and quill in her hand, and signs it with `title`.
/// Returns what she is told and whether her inventory was sent again.
async fn write(ann: &mut Player, title: Option<&str>) -> (Vec<String>, bool) {
    let edit = EditBook {
        slot: orewyn::protocol::VarInt(0),
        pages: vec![String::from("typed").try_into().unwrap()]
            .try_into()
            .unwrap(),
        title: title.map(|t| t.to_owned().try_into().unwrap()),
    };
    ann.client.send_packet(&edit).await.unwrap();
    let arrived = ann.client.seen_in(Duration::from_millis(1200)).await;
    let (mut messages, mut resent) = (Vec::new(), false);
    for event in arrived.unwrap() {
        match event {
            Seen::Screen(s) if s.window == 0 => {
                ann.own = s;
                resent = true;
            }
            Seen::Message(m) => messages.push(m),
            _ => {}
        }
    }
    (messages, resent)
}

#[tokio::test]
async fn a_book_is_written_and_signed_as_the_answer_says() {
    hurry();
    let cases = [
        (SEE, "written_book", "typed", "book 1 Mine"),
        (CHANGE, "written_book", "ours", ""),
        (STOP, "writable_book", "", ""),
    ];
    for (id, kind, text, message) in cases {
        let (instance, mut ann, _dir) = ann_with(id).await;
        instance.command("give Ann writable_book");
        ann.until(|p| p.own.at(36) == some("writable_book", 1))
            .await;
        let (got, resent) = write(&mut ann, Some("Mine")).await;
        assert!(resent, "{id}: the client is told its slot");
        assert_eq!(ann.own.at(36), some(kind, 1), "{id}");
        let components = format!("{:?}", ann.own.components);
        assert!(text.is_empty() || components.contains(text), "{components}");
        assert!(id != STOP || !components.contains("typed"), "{components}");
        assert_eq!(got.join(","), message, "{id}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_lectern_keeps_its_book_when_a_plugin_refuses() {
    hurry();
    for (id, books) in [(SEE, 1), (STOP, 0)] {
        let (instance, mut ann, _dir) = ann_with(id).await;
        instance.command(concat!(
            "setblock 1 63 1 lectern[has_book=true]{Book:{id:\"minecraft:writable_book\",",
            "count:1}}"
        ));
        ann.wait(600).await;
        ann.use_on(LECTERN).await;
        ann.until(|p| p.open.is_some()).await;
        let window = ann.window();
        ann.client.click_button(window, 3).await.unwrap();
        let got = told(&mut ann).await;
        let book = item("writable_book");
        let held: i32 = ann
            .own
            .slots
            .iter()
            .filter(|s| s.1.item == book)
            .map(|s| s.1.count)
            .sum();
        assert_eq!(held, books, "{id} {got:?}");
        let left = ["lectern[has_book=true]", "lectern"][usize::from(id == SEE)];
        assert!(shows(&ann, LECTERN, left), "{id}");
        assert_eq!(
            got.contains(&"lectern minecraft:writable_book".to_owned()),
            id == SEE
        );
        instance.shutdown().await;
    }
}

/// Ann, with 30 levels and the enchantment seed 42, presses the third offer of a table.
async fn enchant(
    id: &str,
) -> (
    Instance,
    Player,
    Vec<String>,
    tempfile::TempDir,
    plugins::Dir,
) {
    let folder = tempfile::tempdir().unwrap();
    let save = folder.path().join("world");
    let (instance, _dir) = start(id, "survival", Some(&save)).await;
    drop(joined(&instance, "Ann").await);
    instance.shutdown().await;
    set_experience(&save, 30, 42);

    let (instance, dir) = start(id, "survival", Some(&save)).await;
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    for item in ["enchanting_table", "diamond_sword", "lapis_lazuli 5"] {
        instance.command(&format!("give Ann {item}"));
        ann.wait(300).await;
    }
    ann.use_on(FLOOR).await;
    for x in 0_i32..=4 {
        for z in -2_i32..=2 {
            if x == 0 || x == 4 || z.abs() == 2 {
                instance.command(&format!("setblock {x} 63 {z} bookshelf"));
            }
        }
    }
    ann.wait(300).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(TABLE).await;
    let window = ann.window();
    ann.click(window, 30, 0, ContainerInput::QuickMove).await;
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.data.get(&2) == Some(&30)).await;
    ann.client.click_button(window, 2).await.unwrap();
    let got = told(&mut ann).await;
    (instance, ann, got, folder, dir)
}

#[tokio::test]
async fn an_enchantment_is_paid_and_given_only_when_allowed() {
    for (id, level, lapis) in [(SEE, 27, 2), (STOP, 30, 5)] {
        let (instance, ann, got, _folder, _dir) = enchant(id).await;
        assert_eq!(ann.experience, Some((level, 0)), "{id} {got:?}");
        assert_eq!(ann.screen().at(1), some("lapis_lazuli", lapis), "{id}");
        let enchanted = format!("{:?}", ann.screen().components).contains("Enchantments");
        assert_eq!(enchanted, id == SEE, "{id}");
        assert_eq!(
            got.contains(&"enchant 2 3".to_owned()),
            id == SEE,
            "{got:?}"
        );
        let paid = got.contains(&"experience -3 ExperienceCause::Enchanting".to_owned());
        assert_eq!(paid, id == SEE, "{got:?}");
        instance.shutdown().await;
    }
}
