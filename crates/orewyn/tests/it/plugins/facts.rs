//! `host:registry`: a plugin reads tags, properties and right tools of blocks and items, and
//! changes a property of a block state, and reads the names and climates of biomes and the tags
//! of fluids, biomes, enchantments and entity types.

use crate::common;
use crate::common::clock::count_ticks;

use common::folders::pack_meta;
use common::plugins;
use common::worlds::{join, seen};
use orewyn::instance::Instance;
use orewyn::tools::testclient::Seen;

/// What the test plugin tells a player who joins an instance with `extra` in its config.
async fn told(extra: &str) -> Vec<String> {
    let dir = plugins::package_of("orewyn_test_facts");
    let config = plugins::config(&dir, extra);
    let instance = Instance::start(&config)
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let (mut client, _) = join(&instance, "Ann").await;
    let said = seen(&mut client, 1000)
        .await
        .into_iter()
        .filter_map(|s| match s {
            Seen::Message(m) => Some(m),
            _ => None,
        })
        .collect();
    instance.shutdown().await;
    said
}

#[tokio::test]
async fn a_plugin_reads_the_facts_of_blocks_items_and_biomes() {
    let said = told("").await;
    assert_eq!(
        said,
        [
            "minecraft:oak_stairs[facing=south,half=bottom,shape=straight,waterlogged=false]",
            "stone true 1.5 true, glowstone 15",
            "bread 64 Some(5)",
            "logs true true",
            "tool false true",
            "minecraft:stone has no property `facing`",
            "minecraft:desert 2 false false",
            "0 true",
            "map 11/11 12/12 13/12 0/0",
            "heights true",
            "[Some(\"minecraft:chest\"), Some(\"minecraft:sign\"), None]",
            "tags false/false false/false false/false false/false",
            "skeleton stray wither_skeleton skeleton_horse bogged parched",
            "1600 0 false false false, 0 20 false false false, 0 0 true false false, \
             0 0 false false true",
        ]
    );
}

#[tokio::test]
async fn a_plugin_reads_what_a_data_pack_adds_to_a_tag() {
    let folder = tempfile::tempdir().unwrap();
    pack_meta(folder.path(), "p");
    for (tag, member) in [
        ("fluid/water", "lava"),
        ("worldgen/biome/is_forest", "desert"),
        ("enchantment/exclusive_set/damage", "mending"),
        ("entity_type/skeletons", "pig"),
    ] {
        let file = format!("datapacks/p/data/minecraft/tags/{tag}.json");
        let file = folder.path().join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, format!(r#"{{"values": ["minecraft:{member}"]}}"#)).unwrap();
    }
    let world = format!(
        "[worlds.\"orewyn:world\"]\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
        folder.path().display()
    );
    let said = told(&world).await;
    assert_eq!(
        said[said.len() - 3..said.len() - 1],
        [
            "tags true/true true/true true/true true/true",
            "skeleton stray wither_skeleton skeleton_horse bogged parched pig",
        ]
    );
}
