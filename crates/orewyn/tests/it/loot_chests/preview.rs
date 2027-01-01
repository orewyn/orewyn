//! A plugin draws the biome preview of a treasure map that a chest makes (ADR-3208).

use orewyn::tools::testclient::MapPicture;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use crate::common;
use common::building::{item, joined};
use common::inventory::Player;
use common::plugins;

const CHEST: [i32; 3] = [2, 63, 0];

/// The colour that the plugin `test:preview` gives the biome of a pixel. The map covers 256
/// blocks from x 960 in steps of 2, and the generator changes biome at x 1000.
fn expected(pixel: usize) -> u8 {
    if pixel % 128 < 20 { 6 } else { 10 }
}

#[tokio::test]
async fn a_plugin_draws_the_biomes_of_a_new_treasure_map() {
    let dir = plugins::packages_of(&[
        "orewyn_test_landmarks",
        "orewyn_test_preview",
        "orewyn_test_loot_fill",
    ]);
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
         game-mode = \"survival\"\ngenerator = \"test:landmarks\"\nspawn = [0.5, 63.0, 0.5]\n";
    let instance = plugins::start(&dir, config).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command(
        "setblock 2 63 0 chest{LootTable:\"minecraft:chests/shipwreck_map\",LootTableSeed:42L}",
    );
    ann.wait(500).await;
    ann.use_on(CHEST).await;

    let map = item("buried_treasure_map");
    ann.until(|ann| (0..27).any(|s| ann.screen().at(s).is_some_and(|s| s.item == map)))
        .await;
    let slot = (0..27)
        .find(|&s| ann.screen().at(s).is_some_and(|s| s.item == map))
        .unwrap();
    let slot = i16::try_from(slot).unwrap();
    ann.click(ann.window(), slot, 0, ContainerInput::QuickMove)
        .await;

    let mut picture = MapPicture::default();
    crate::containers::maps::until(&mut ann.client, &mut picture, |p| {
        p.colors.iter().enumerate().all(|(i, c)| *c == expected(i))
    })
    .await;
    instance.shutdown().await;
}
