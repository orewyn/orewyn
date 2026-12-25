//! The anvil: what a client sees on it, gets from it and pays for it.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;
use crate::containers_enchanting::set_experience;

use common::building::{item, joined, registry_id, start, state_of, world};
use common::inventory::{Player, some};
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::RenameItem;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

/// The top of the floor block under the anvil.
const FLOOR: [i32; 3] = [2, 62, 0];
const ANVIL: [i32; 3] = [2, 63, 0];
/// The level event of a used anvil and of one that breaks.
const SOUNDS: [i32; 2] = [1030, 1029];

async fn type_name(player: &mut Player, name: &str) {
    let packet = RenameItem {
        name: name.to_owned().try_into().unwrap(),
    };
    player.client.send_packet(&packet).await.unwrap();
}

/// Ann at an open anvil with `level` levels and the items of `give` in the hotbar, in order.
async fn ann_at_an_anvil(level: i32, give: &[&str]) -> (tempfile::TempDir, Instance, Player) {
    let dir = tempfile::tempdir().unwrap();
    let save = dir.path().join("world");
    let config = world("survival", 0.5, Some(&save));
    let instance = start(&config, "stone").await;
    drop(joined(&instance, "Ann").await);
    instance.shutdown().await;
    set_experience(&save, level, 1);

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    for item in std::iter::once(&"anvil").chain(give) {
        instance.command(&format!("give Ann {item}"));
        ann.wait(300).await;
    }
    ann.use_on(FLOOR).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(ANVIL).await;
    assert_eq!(
        ann.opened.expect("a screen").1,
        registry_id("menu", "anvil")
    );
    (dir, instance, ann)
}

#[tokio::test]
async fn an_anvil_names_an_item_for_one_level() {
    let (_dir, instance, mut ann) = ann_at_an_anvil(2, &["diamond_sword"]).await;
    let window = ann.window();
    // Two inputs, the result and 27 main slots are before the hotbar.
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    type_name(&mut ann, "Edge").await;
    ann.until(|p| p.data.get(&0) == Some(&1)).await;
    assert_eq!(ann.screen().at(2), some("diamond_sword", 1));

    ann.click(window, 2, 0, ContainerInput::Pickup).await;
    ann.until(|p| p.experience == Some((1, 0))).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().cursor, some("diamond_sword", 1));
    assert_eq!(ann.screen().at(0), None);
    assert!(
        ann.events.iter().any(|e| SOUNDS.contains(e)),
        "{:?}",
        ann.events
    );
    ann.click(window, 3, 0, ContainerInput::Pickup).await;
    ann.wait(400).await;
    let named = format!("{:?}", ann.screen().components);
    assert!(named.contains("Edge"), "{named}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_anvil_gives_nothing_to_a_player_without_the_levels() {
    let (_dir, instance, mut ann) = ann_at_an_anvil(0, &["diamond_sword"]).await;
    let window = ann.window();
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    type_name(&mut ann, "Edge").await;
    ann.until(|p| p.data.get(&0) == Some(&1)).await;
    for input in [ContainerInput::Pickup, ContainerInput::QuickMove] {
        ann.click(window, 2, 0, input).await;
    }
    ann.wait(400).await;
    assert_eq!(ann.screen().cursor, None);
    assert_eq!(ann.screen().at(0), some("diamond_sword", 1));
    assert!(ann.events.is_empty(), "{:?}", ann.events);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_anvil_makes_nothing_of_two_different_items() {
    let (_dir, instance, mut ann) = ann_at_an_anvil(5, &["stone 3", "dirt"]).await;
    let window = ann.window();
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    type_name(&mut ann, "Rocks").await;
    ann.wait(600).await;
    assert_eq!(ann.screen().at(0), some("stone", 3));
    assert_eq!(ann.screen().at(1), some("dirt", 1));
    assert_eq!(ann.screen().at(2), None);
    assert_eq!(ann.data.get(&0), Some(&0));
    // Stone and dirt make nothing together; stone alone gets the name.
    ann.click(window, 1, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.data.get(&0) == Some(&1)).await;
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.experience == Some((4, 0))).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), None);
    let slots = &ann.screen().slots;
    assert!(
        slots
            .iter()
            .any(|s| s.1.item == item("stone") && s.1.count == 3),
        "{slots:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn an_anvil_that_is_used_often_gets_chipped() {
    let (_dir, instance, mut ann) = ann_at_an_anvil(150, &["diamond_sword"]).await;
    let window = ann.window();
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    let [x, y, z] = ANVIL;
    let whole = ann.client.block_at(x, y, z);
    // Each use wears it with a chance of 12 %: 100 uses leave it whole once in 300 000 runs.
    let mut uses = 0_i32;
    while ann.client.block_at(x, y, z) == whole {
        assert!(uses < 100, "the anvil never wore");
        let levels = 150 - uses;
        type_name(&mut ann, ["Edge", "Point"][usize::from(uses % 2 == 1)]).await;
        ann.until(|p| p.screen().at(2).is_some()).await;
        ann.click(window, 2, 0, ContainerInput::Pickup).await;
        ann.until(|p| p.experience.is_some_and(|e| e.0 < levels))
            .await;
        ann.click(window, 0, 0, ContainerInput::Pickup).await;
        ann.until(|p| p.screen().at(0).is_some()).await;
        ann.wait(100).await;
        uses += 1;
    }
    let chipped = ["north", "south", "west", "east"]
        .map(|facing| state_of(&format!("chipped_anvil[facing={facing}]")));
    assert!(chipped.contains(&ann.client.block_at(x, y, z)));
    instance.shutdown().await;
}
