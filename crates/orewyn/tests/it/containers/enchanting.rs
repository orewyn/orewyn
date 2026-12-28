//! The enchanting table: what a client sees on it and gets from it.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::io::Write as _;
use std::path::Path;

use crate::common;
use crate::statistics::Screen;

use common::building::{give_ann, joined, registry_id, start, world};
use common::inventory::{Player, some};
use common::worlds::join;
use flate2::Compression;
use flate2::write::GzEncoder;
use orewyn::protocol::{Nbt, NbtCompound};
use orewyn::storage::anvil::read_gzip_nbt;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

/// The top of the floor block under the table.
const FLOOR: [i32; 3] = [2, 62, 0];
const TABLE: [i32; 3] = [2, 63, 0];

/// Sets the level and the enchantment seed in the one saved player of `save`.
pub(crate) fn set_experience(save: &Path, level: i32, seed: i32) {
    let mut files = std::fs::read_dir(save.join("players/data")).unwrap();
    let path = files.next().unwrap().unwrap().path();
    let mut root = read_gzip_nbt(&path).unwrap();
    root.insert("XpLevel", Nbt::Int(level));
    root.insert("XpSeed", Nbt::Int(seed));
    write_gzip_nbt(&path, &root);
}

/// Writes a gzipped NBT file, as vanilla saves its data.
pub(crate) fn write_gzip_nbt(path: &Path, root: &NbtCompound) {
    let mut raw = Vec::new();
    root.encode_named("", &mut raw);
    let mut gz = GzEncoder::new(std::fs::File::create(path).unwrap(), Compression::default());
    gz.write_all(&raw).unwrap();
    gz.finish().unwrap();
}

/// A diamond sword with 15 bookshelves and seed 42 is offered: 4, 9 and 30 levels, the last for Knockback II and Sweeping Edge III.
#[tokio::test]
async fn a_table_enchants_as_vanilla_does_for_the_seed() {
    let dir = tempfile::tempdir().unwrap();
    let save = dir.path().join("world");
    let config = world("survival", 0.5, Some(&save));
    let instance = start(&config, "stone").await;
    drop(joined(&instance, "Ann").await);
    instance.shutdown().await;
    set_experience(&save, 30, 42);

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    let items = ["enchanting_table", "diamond_sword", "lapis_lazuli 5"];
    give_ann(&instance, &mut ann, &items).await;
    ann.use_on(FLOOR).await;
    // A ring of bookshelves two blocks out from the table.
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
    assert_eq!(
        ann.opened.expect("a screen").1,
        registry_id("menu", "enchantment")
    );
    let window = ann.window();
    // The item, the lapis lazuli and 27 main slots are before the hotbar.
    ann.click(window, 30, 0, ContainerInput::QuickMove).await;
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.data.get(&2) == Some(&30)).await;
    let data = |p: &Player| (0..10).map(|i| p.data[&i]).collect::<Vec<_>>();
    assert_eq!(data(&ann), [4, 9, 30, 42, 33, 33, 37, 1, 2, 3]);

    ann.client.click_button(window, 2).await.unwrap();
    ann.until(|p| p.experience == Some((27, 0))).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), some("diamond_sword", 1));
    assert_eq!(ann.screen().at(1), some("lapis_lazuli", 2));
    let enchanted = format!("{:?}", ann.screen().components);
    assert!(enchanted.contains("Enchantments"), "{enchanted}");
    // The next seed gives other offers, and an enchanted item gets none.
    assert_eq!(data(&ann)[0..3], [0, 0, 0]);
    assert_ne!(data(&ann)[3], 42);

    let screen = Screen::ask(&mut ann.client).await;
    assert_eq!(screen.custom("enchant_item"), Some(1));

    // Closing gives both back.
    ann.close().await;
    assert!(format!("{:?}", ann.own.components).contains("Enchantments"));
    instance.shutdown().await;
}
