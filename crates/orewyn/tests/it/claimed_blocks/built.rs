//! A head that a plugin claims for `build`: `test:movers` makes an allay of a carved pumpkin on
//! two blocks of snow, set by a player or a dispenser, and leaves every other pattern unbuilt ([ADR-3055](../../../../../docs/adr/ADR-3055-plugins-build-mobs-of-blocks.md)).

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use crate::wither::{built, only, settle};
use common::building::{assert_blocks, joined, passes, place, providers, state_of, world};
use common::folders::pack_meta;
use common::plugins::{Dir, config, stage};
use common::scene;
use common::worlds::until;

const MOVERS: &str = "id = \"test:movers\"\nversion = \"1.0.0\"\n\
     [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:entities/write\",\n\
     \"host:players/read\", \"host:progress/write\", \"host:inventory/read\", \"host:inventory/write\", \"host:recipes/read\", \"host:log/write\"]\n\
     [blocks]\n\"minecraft:carved_pumpkin\" = [\"build\"]\n";

/// A data pack's own advancement for the allay that the plugin builds.
const ADVANCEMENT: &str = r#"{"display":{"icon":{"id":"minecraft:stone"},"title":"Built",
    "description":"Built"},"criteria":{"built":{"trigger":"minecraft:summoned_entity",
    "conditions":{"entity":{"type":"minecraft:entity_properties","entity":"this",
    "predicate":{"minecraft:entity_type":"minecraft:allay"}}}}}}"#;

async fn start() -> (Dir, Instance, TestClient) {
    common::logs::capture();
    let dir = scene::add(stage(&[("orewyn_test_movers", &[MOVERS.to_owned()])]));
    let folder = dir.path.join("world");
    pack_meta(&folder, "p");
    let file = folder.join("datapacks/p/data/test/advancement/built.json");
    std::fs::create_dir_all(file.parent().expect("a file has a folder")).unwrap();
    std::fs::write(file, ADVANCEMENT).unwrap();
    let config = config(&dir, &world("creative", 0.5, Some(&folder)));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let ann = joined(&instance, "Ann").await;
    (dir, instance, ann)
}

#[tokio::test]
async fn a_plugin_builds_its_pattern_of_a_head() {
    let (_dir, instance, mut ann) = start().await;
    let [gold, air] = ["gold_block", "air"].map(state_of);
    scene::block(&instance, [2, 63, 0], "snow_block");
    scene::block(&instance, [2, 64, 0], "snow_block");
    passes(&mut ann, [2, 64, 0], "snow_block").await;
    place(&mut ann, "carved_pumpkin", [2, 64, 0], 1).await;
    let left = [([2, 63, 0], gold), ([2, 64, 0], air), ([2, 65, 0], air)];
    built(&mut ann, "allay", &left).await;

    // A dispenser's head is not in the world when the plugin is asked.
    scene::block(&instance, [2, 63, 3], "snow_block");
    scene::block(&instance, [2, 64, 3], "snow_block");
    scene::block(
        &instance,
        [3, 65, 3],
        "dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:carved_pumpkin\",count:1}]}",
    );
    passes(&mut ann, [3, 65, 3], "dispenser[facing=west]").await;
    scene::block(&instance, [4, 65, 3], "redstone_block");
    let left = [([2, 63, 3], gold), ([2, 64, 3], air), ([2, 65, 3], air)];
    built(&mut ann, "allay", &left).await;

    // A pattern that the plugin leaves builds no golem.
    scene::block(&instance, [2, 63, -3], "iron_block");
    for z in -4..=-2 {
        scene::block(&instance, [2, 64, z], "iron_block");
    }
    passes(&mut ann, [2, 64, -2], "iron_block").await;
    place(&mut ann, "carved_pumpkin", [2, 64, -3], 1).await;
    let head = state_of("carved_pumpkin[facing=north]");
    let got = settle(&mut ann, |ann, _| ann.block_at(2, 65, -3) == head).await;
    only(&mut ann, &got, &[]).await;
    assert_blocks(&ann, &[([2, 64, -3], state_of("iron_block"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_data_pack_advancement_counts_the_mob_that_a_plugin_builds() {
    let (_dir, instance, mut ann) = start().await;
    scene::block(&instance, [2, 63, 0], "snow_block");
    scene::block(&instance, [2, 64, 0], "snow_block");
    passes(&mut ann, [2, 64, 0], "snow_block").await;
    place(&mut ann, "carved_pumpkin", [2, 64, 0], 1).await;
    let earned = |seen: &[Seen]| {
        seen.iter().any(|s| {
            matches!(s, Seen::Advancements { obtained, .. }
                if obtained.iter().any(|(id, _)| id == "test:built"))
        })
    };
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let seen = until(&mut ann, read, earned).await;
    assert!(earned(&seen), "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_learns_what_the_player_may_not_change() {
    let (_dir, instance, mut ann) = start().await;
    // The border runs between the head and the far end of its row of snow.
    scene::border(&instance, [0.0, 0.0], 7.0);
    scene::block(&instance, [3, 63, 0], "snow_block");
    scene::block(&instance, [4, 63, 0], "snow_block");
    passes(&mut ann, [4, 63, 0], "snow_block").await;
    place(&mut ann, "carved_pumpkin", [2, 62, 0], 1).await;
    // The head is there, so the allay would be too.
    let air = state_of("air");
    let got = settle(&mut ann, |ann, _| ann.block_at(2, 63, 0) != air).await;
    only(&mut ann, &got, &[]).await;
    let snow = state_of("snow_block");
    assert_blocks(&ann, &[([3, 63, 0], snow), ([4, 63, 0], snow)]);
    instance.shutdown().await;
}
