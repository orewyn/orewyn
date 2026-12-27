//! A claimed smithing table and anvil: a client gets what `test:stations` says and pays what
//! it asks ([ADR-0667](../../../../../../docs/adr/ADR-0667-plugins-run-smithing-tables-and-anvils.md)).

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::RenameItem;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{Dir, open, put, start_in, stations};
use crate::common::building::joined;
use crate::common::inventory::{Player, some};
use crate::containers::enchanting::set_experience;

/// Ann with `level` levels at an open anvil, with `items` in its two slots.
async fn at_an_anvil(level: i32, items: &[&str]) -> (Dir, tempfile::TempDir, Instance, Player) {
    let dir = stations();
    let temp = tempfile::tempdir().unwrap();
    let save = temp.path().join("world");
    let instance = start_in(&dir, &save).await;
    drop(joined(&instance, "Ann").await);
    instance.shutdown().await;
    set_experience(&save, level, 1);

    let instance = start_in(&dir, &save).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    open(&instance, &mut ann, "anvil", items).await;
    // Two inputs, the result and 27 main slots before the hotbar.
    put(&mut ann, 30, 2).await;
    (dir, temp, instance, ann)
}

#[tokio::test]
async fn a_claimed_anvil_takes_the_levels_and_the_material_that_its_plugin_says() {
    let (_dir, _temp, instance, mut ann) = at_an_anvil(10, &["stick", "diamond 5"]).await;
    let window = ann.window();
    let name = RenameItem {
        name: "Rod".to_owned().try_into().unwrap(),
    };
    ann.client.send_packet(&name).await.unwrap();
    ann.until(|p| {
        p.data.get(&0) == Some(&3) && format!("{:?}", p.screen().components).contains("Rod")
    })
    .await;
    assert_eq!(ann.screen().at(2), some("blaze_rod", 1));
    ann.click(window, 2, 0, ContainerInput::Pickup).await;
    ann.until(|p| p.experience == Some((7, 0))).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().cursor, some("blaze_rod", 1));
    assert_eq!(ann.screen().at(0), None);
    assert_eq!(ann.screen().at(1), some("diamond", 3));
    assert_eq!(ann.screen().at(2), None);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_anvil_keeps_an_addition_of_which_nothing_is_used() {
    let (_dir, _temp, instance, mut ann) = at_an_anvil(2, &["stick", "emerald"]).await;
    let window = ann.window();
    ann.until(|p| p.data.get(&0) == Some(&1)).await;
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.experience == Some((1, 0))).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), None);
    assert_eq!(ann.screen().at(1), some("emerald", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_smithing_table_repeats_what_its_plugin_says_on_a_shift_click() {
    let dir = stations();
    let save = tempfile::tempdir().unwrap();
    let instance = start_in(&dir, &save.path().join("world")).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let items = ["stick 3", "diamond 2"];
    open(&instance, &mut ann, "smithing_table", &items).await;
    // Three inputs, the result and 27 main slots before the hotbar.
    put(&mut ann, 31, 2).await;
    ann.until(|p| p.screen().at(3).is_some()).await;
    assert_eq!(ann.screen().at(3), some("blaze_rod", 1));
    let window = ann.window();
    ann.click(window, 3, 0, ContainerInput::QuickMove).await;
    ann.wait(600).await;
    assert_eq!(ann.screen().at(0), some("stick", 1));
    assert_eq!(ann.screen().at(1), None);
    assert_eq!(ann.screen().at(3), None);
    let rods = ann.screen().slots.iter().filter(|s| s.0 > 3);
    let rods: i32 = rods.map(|s| s.1.count).sum();
    assert_eq!(rods, 2, "{:?}", ann.screen());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_claimed_smithing_table_has_no_vanilla_recipes() {
    let dir = stations();
    let save = tempfile::tempdir().unwrap();
    let instance = start_in(&dir, &save.path().join("world")).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let items = ["bolt_armor_trim_smithing_template", "iron_boots", "diamond"];
    open(&instance, &mut ann, "smithing_table", &items).await;
    put(&mut ann, 31, 3).await;
    ann.wait(600).await;
    assert_eq!(
        ann.screen().at(0),
        some("bolt_armor_trim_smithing_template", 1)
    );
    assert_eq!(ann.screen().at(2), some("diamond", 1));
    assert_eq!(ann.screen().at(3), None);
    instance.shutdown().await;
}
