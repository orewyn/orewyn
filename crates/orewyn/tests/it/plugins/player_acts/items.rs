//! Books, lecterns and enchanting tables.

use crate::common::clock::hurry;
use crate::common::scene;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::EditBook;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{ALL, CHANGE, FLOOR, SEE, STOP, ann_with, answered, shows, start, told};
use crate::common::building::{item, joined, start_plugins, world};
use crate::common::inventory::{Player, some};
use crate::common::plugins;
use crate::common::worlds::join;
use crate::containers::enchanting::set_experience;

const LECTERN: [i32; 3] = [1, 63, 1];
const TABLE: [i32; 3] = [2, 63, 0];

/// Ann writes one page into the book and quill in her hand, and signs it with `title`.
pub(super) async fn write(ann: &mut Player, title: Option<&str>) {
    let edit = EditBook {
        slot: orewyn::protocol::VarInt(0),
        pages: vec![String::from("typed").try_into().unwrap()]
            .try_into()
            .unwrap(),
        title: title.map(|t| t.to_owned().try_into().unwrap()),
    };
    // Forgotten, so that only an inventory that is sent again shows.
    ann.own.size = 0;
    ann.client.send_packet(&edit).await.unwrap();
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
        scene::give(&instance, "Ann", "writable_book", 1);
        ann.until(|p| p.own.at(36) == some("writable_book", 1))
            .await;
        write(&mut ann, Some("Mine")).await;
        let written = |p: &Player| {
            p.own.size > 0
                && p.own.at(36) == some(kind, 1)
                && format!("{:?}", p.own.components).contains(text)
        };
        let got = if message.is_empty() {
            ann.until(written).await;
            answered(&mut ann).await
        } else {
            let said = |p: &Player, said: &[String]| written(p) && !said.is_empty();
            told(&mut ann, said).await
        };
        assert!(ann.own.size > 0, "{id}: the client is told its slot");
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
    for (id, books) in [(SEE, 1), (STOP, 0)] {
        let (instance, mut ann, _dir) = ann_with(id).await;
        instance.command(concat!(
            "setblock 1 63 1 lectern[has_book=true]{Book:{id:\"minecraft:writable_book\",",
            "count:1}}"
        ));
        ann.until(|p| shows(p, LECTERN, "lectern[has_book=true]"))
            .await;
        ann.use_on(LECTERN).await;
        ann.until(|p| p.open.is_some()).await;
        let window = ann.window();
        ann.client.click_button(window, 3).await.unwrap();
        let book = item("writable_book");
        let held = |p: &Player| -> i32 {
            let slots = p.own.slots.iter();
            slots.filter(|s| s.1.item == book).map(|s| s.1.count).sum()
        };
        let left = ["lectern[has_book=true]", "lectern"][usize::from(id == SEE)];
        let got = if id == SEE {
            let heard = "lectern minecraft:writable_book".to_owned();
            let taken = |p: &Player, said: &[String]| {
                said.contains(&heard) && held(p) == books && shows(p, LECTERN, left)
            };
            told(&mut ann, taken).await
        } else {
            answered(&mut ann).await
        };
        assert_eq!(held(&ann), books, "{id} {got:?}");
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

    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_acts",
        "orewyn_test_stations",
    ]));
    let dir = ALL
        .iter()
        .fold(dir, |d, other| d.toggle(other, *other == id));
    let instance = start_plugins(&dir, &world("survival", 0.5, Some(&save))).await;
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    // The floor must have arrived before she places the table on it.
    ann.until(|p| shows(p, FLOOR, "stone") && p.experience.is_some())
        .await;
    for (slot, item) in ["enchanting_table", "stick", "lapis_lazuli 5"]
        .iter()
        .enumerate()
    {
        scene::stack(&instance, "Ann", item);
        ann.until(|p| p.own.at(36 + slot).is_some()).await;
    }
    ann.use_on(FLOOR).await;
    ann.until(|p| shows(p, TABLE, "enchanting_table")).await;
    for x in 0_i32..=4 {
        for z in -2_i32..=2 {
            if x == 0 || x == 4 || z.abs() == 2 {
                scene::block(&instance, [x, 63, z], "bookshelf");
            }
        }
    }
    // The last of the shelves.
    ann.until(|p| shows(p, [4, 63, 2], "bookshelf")).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(TABLE).await;
    ann.until(|p| p.open.is_some()).await;
    let window = ann.window();
    ann.click(window, 30, 0, ContainerInput::QuickMove).await;
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.data.get(&2) == Some(&10)).await;
    ann.client.click_button(window, 2).await.unwrap();
    let got = if id == SEE {
        let lines = ["enchant 2 7", "experience -7 ExperienceCause::Enchanting"];
        let paid = |p: &Player, said: &[String]| {
            p.experience == Some((23, 0))
                && p.screen().at(1) == some("lapis_lazuli", 2)
                && format!("{:?}", p.screen().components).contains("Enchantments")
                && lines.iter().all(|line| said.iter().any(|s| s == line))
        };
        told(&mut ann, paid).await
    } else {
        answered(&mut ann).await
    };
    (instance, ann, got, folder, dir)
}

#[tokio::test]
async fn an_enchantment_is_paid_and_given_only_when_allowed() {
    for (id, level, lapis) in [(SEE, 23, 2), (STOP, 30, 5)] {
        let (instance, ann, got, _folder, _dir) = enchant(id).await;
        assert_eq!(ann.experience, Some((level, 0)), "{id} {got:?}");
        assert_eq!(ann.screen().at(1), some("lapis_lazuli", lapis), "{id}");
        let enchanted = format!("{:?}", ann.screen().components).contains("Enchantments");
        assert_eq!(enchanted, id == SEE, "{id}");
        assert_eq!(
            got.contains(&"enchant 2 7".to_owned()),
            id == SEE,
            "{got:?}"
        );
        let paid = got.contains(&"experience -7 ExperienceCause::Enchanting".to_owned());
        assert_eq!(paid, id == SEE, "{got:?}");
        instance.shutdown().await;
    }
}
