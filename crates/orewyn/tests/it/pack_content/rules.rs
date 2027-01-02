//! The rules that vanilla decides by a tag follow the tags of the world's packs: points of
//! interest, the undead, what can be climbed, and what paths and spawns ask of a block.

use crate::common::scene;
use crate::common::scene::start;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, TestClient};

use crate::common;
use crate::environment::{stand_at, teleported, watch};
use common::building::{joined, providers, with_mobs, world};
use common::folders::pack_meta;
use common::lists::{Lists, answer};
use common::plugins;
use common::worlds::{messages_until, seen};

/// A world whose one pack has `values` in the tag file `tag`, with Ann as an operator.
async fn tagged(mode: &str, tag: &str, values: &str) -> (Instance, TestClient, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    pack_meta(folder.path(), "p");
    let file = folder
        .path()
        .join("datapacks/p/data/minecraft/tags")
        .join(tag);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, format!(r#"{{"values": [{values}]}}"#)).unwrap();
    let lists = Lists::new(&format!("pack-rules-{}", tag.replace(['/', '.'], "-")));
    let world = world(mode, 0.5, Some(folder.path()));
    let config = lists.toml() + &with_mobs(&world);
    let instance = start(&config, "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann, folder)
}

#[tokio::test]
async fn a_pack_adds_a_block_to_a_point_of_interest_tag() {
    let tag = "point_of_interest_type/bee_home.json";
    let (instance, mut ann, _folder) = tagged("creative", tag, r#""minecraft:lodestone""#).await;
    scene::block(&instance, [3, 63, 0], "minecraft:lodestone");
    seen(&mut ann, 800).await;
    let said = answer(&mut ann, "locate poi #minecraft:bee_home").await;
    assert!(said.contains("minecraft:lodestone"), "{said}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pack_makes_a_mob_undead() {
    let tag = "entity_type/inverted_healing_and_harm.json";
    let (instance, mut ann, _folder) = tagged("creative", tag, r#""minecraft:pig""#).await;
    scene::summon(&instance, "minecraft:pig", [3.5, 63.0, 0.5], "{NoAI:1b}");
    seen(&mut ann, 800).await;
    // Healing hurts the undead: a dose of the second level takes more than a pig has.
    scene::effect(&instance, "@e[type=pig]", "minecraft:instant_health", 1, 1);
    seen(&mut ann, 2_000).await;
    let said = answer(&mut ann, "scene count @e[type=pig]").await;
    assert!(said.contains("No entity was found"), "{said}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pack_block_that_can_be_climbed_breaks_a_fall() {
    let tag = "block/climbable.json";
    let (instance, mut ann, _folder) =
        tagged("survival", tag, r#""minecraft:structure_void""#).await;
    scene::block(&instance, [0, 64, 0], "minecraft:structure_void strict");
    seen(&mut ann, 800).await;
    teleported(&instance, &mut ann, 73.0).await;
    stand_at(&mut ann, 68.0, false).await;
    stand_at(&mut ann, 64.5, false).await;
    stand_at(&mut ann, 63.0, true).await;
    let got = watch(&mut ann, 1_500).await;
    let hurt = got.iter().any(|f| matches!(f, Fought::Health(_)));
    assert!(!hurt, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pack_makes_a_mob_immune_to_an_effect() {
    let tag = "entity_type/immune_to_poison.json";
    let (instance, mut ann, _folder) = tagged("creative", tag, r#""minecraft:pig""#).await;
    scene::summon(&instance, "minecraft:pig", [3.5, 63.0, 0.5], "{NoAI:1b}");
    seen(&mut ann, 800).await;
    let said = answer(&mut ann, "effect give @e[type=pig] minecraft:poison").await;
    assert!(said.starts_with("Unable to apply this effect"), "{said}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pack_block_that_mobs_may_not_spawn_inside_stops_natural_spawns() {
    let tag = "block/prevent_mob_spawning_inside.json";
    let (instance, mut ann, _folder) = tagged("creative", tag, r#""minecraft:air""#).await;
    scene::time(&instance, 18_000);
    seen(&mut ann, 4_000).await;
    let said = answer(&mut ann, "scene count @e[type=!player]").await;
    assert!(said.contains("No entity was found"), "{said}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_path_follows_the_block_tags_of_a_pack() {
    let dir = plugins::package_of("orewyn_test_paths");
    let folder = dir.path.join("world");
    pack_meta(&folder, "p");
    // A path walks into a rail, so in this tag it goes straight through a wall of stone.
    let tags = folder.join("datapacks/p/data/minecraft/tags/block/pathfinding");
    std::fs::create_dir_all(&tags).unwrap();
    std::fs::write(
        tags.join("rails.json"),
        r#"{"values": ["minecraft:stone"]}"#,
    )
    .unwrap();
    let lists = Lists::new("pack-rules-paths");
    let world = format!(
        "[worlds.\"orewyn:world\"]\ngenerator = \"test:flat\"\nstorage = \"vanilla:anvil\"\n\
         path = {:?}\nspawn = [0.5, 63.0, 0.5]\n",
        folder.display().to_string()
    );
    let config = plugins::config(&dir, &(lists.toml() + &world));
    let flat = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &flat)
        .await
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 600).await;
    ann.command("wall").await.unwrap();
    let wait = std::time::Duration::from_secs(20);
    let said = messages_until(&mut ann, "reached true around false", wait).await;
    assert_eq!(
        said.last().map(String::as_str),
        Some("reached true around false")
    );
    instance.shutdown().await;
}
