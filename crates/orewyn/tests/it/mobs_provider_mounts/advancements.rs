//! Getting on a vehicle and riding through lava earn advancements (issue #3732).

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};
use serde_json::json;

use super::{appears, click, empty_hand, hold, riders, saddle_and_mount, summon};
use crate::advancements::Told;
use crate::common::building::{joined, registry_id};
use crate::common::clock::InGame;
use crate::common::folders::{pack_meta, vanilla_advancements};
use crate::common::worlds::{join, others_until};
use crate::common::{plugins, scene};

/// A creative world in `folder` with vanilla's advancements, and one for getting on with a
/// diamond in hand.
async fn world(folder: &Path) -> (Instance, TestClient) {
    vanilla_advancements(folder);
    pack_meta(folder, "test");
    let packed = folder.join("datapacks/test/data/test/advancement");
    std::fs::create_dir_all(&packed).unwrap();
    // Only an advancement with a display is told to the client.
    let armed = json!({
        "display": { "icon": { "id": "minecraft:saddle" }, "title": "Armed", "description": "" },
        "criteria": { "done": {
            "trigger": "minecraft:started_riding",
            "conditions": { "player": { "type": "minecraft:entity_properties", "entity": "this",
                "predicate": { "minecraft:equipment": {
                    "mainhand": { "items": "minecraft:diamond" },
                }}}},
        }},
    });
    std::fs::write(packed.join("armed.json"), armed.to_string()).unwrap();
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let config = format!(
        "[worlds]\nview-distance = 6\n[worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
         spawn = [0.5, 63.0, 0.5]\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
        folder.display()
    );
    let instance = plugins::start(&dir, &config).await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

/// Ann places a boat beside the spot where mobs are summoned, looking down to the east.
async fn place_boat(ann: &mut TestClient) -> i32 {
    ann.move_to(-1.5, 63.0, 0.5).await.unwrap();
    hold(ann, "oak_boat").await;
    ann.use_item(InteractionHand::MainHand, (-90.0, 45.0), 1)
        .await
        .unwrap();
    let kind = registry_id("entity_type", "oak_boat");
    let spawned = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind: k, .. } if *k == kind => Some(*id),
            _ => None,
        })
    };
    spawned(&others_until(ann, |got| spawned(got).is_some()).await).unwrap()
}

#[tokio::test]
async fn getting_into_a_boat_with_a_goat_earns_the_advancement() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = world(&dir.path().join("world")).await;
    let boat = place_boat(&mut ann).await;
    // The goat boards by itself.
    scene::summon(&instance, "goat", [0.5, 63.0, 0.5], "{}");
    riders(&mut ann, boat, 1).await;

    empty_hand(&mut ann).await;
    click(&mut ann, boat).await;
    let name = "husbandry/ride_a_boat_with_a_goat";
    Told::default()
        .hear(&mut ann, name, "ride_a_boat_with_a_goat")
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn whoever_gets_in_beside_a_player_counts_as_getting_on_for_them_too() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = world(&dir.path().join("world")).await;
    let boat = place_boat(&mut ann).await;
    empty_hand(&mut ann).await;
    click(&mut ann, boat).await;
    riders(&mut ann, boat, 1).await;

    // What Ann holds only after she got in: she can earn this only if she is told again.
    hold(&mut ann, "diamond").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    appears(&mut bob, boat).await;
    empty_hand(&mut bob).await;
    click(&mut bob, boat).await;
    Told::default()
        .hear_of(&mut ann, "test:armed", "done")
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn riding_a_strider_far_over_lava_earns_the_advancement() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = world(&dir.path().join("world")).await;
    scene::fill(&instance, [2, 62, -2], [64, 62, 2], "lava");
    let strider = summon(&instance, &mut ann, "strider").await;
    saddle_and_mount(&mut ann, strider, "saddle").await;
    hold(&mut ann, "warped_fungus_on_a_stick").await;
    let mut told = Told::default();
    // It floats a little below the surface of the lava.
    let mut x = 3.5;
    let id = "minecraft:nether/ride_strider_in_overworld_lava";
    while x < 56.0 {
        ann.move_vehicle((x, 62.5, 0.5), -90.0).await.unwrap();
        told.take(ann.seen_in(Duration::from_millis(100)).await.unwrap());
        assert!(
            x > 53.0 || !told.has_of(id, "ride_entity_distance"),
            "earned before 50 blocks, at {x}"
        );
        x += 0.5;
    }
    told.hear_of(&mut ann, id, "ride_entity_distance").await;
    instance.shutdown().await;
}
