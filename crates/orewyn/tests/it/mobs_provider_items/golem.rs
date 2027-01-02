//! The copper golem of a plugin's world (`test:herd`): a client sees it keep what the plugin
//! puts in its hand, show that it weathered, also after a restart, and drop all it held when
//! it dies.

use crate::common::scene;
use std::path::Path;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::building::item;
use common::mobs::dropped;
use common::plugins;
use common::worlds::join;

const WORLD: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
    game-mode = \"creative\"\ngenerator = \"test:flat\"\nphysics = \"vanilla:physics\"\n\
    mobs = \"test:herd\"\nspawn = [0.5, 63.0, 0.5]\nstorage = \"vanilla:anvil\"\n";

/// The indices of the stage of weathering of a copper golem and of what it does.
const WEATHER: u8 = 16;
const DOES: u8 = 17;
/// The equipment slot of the main hand of a client.
const MAIN_HAND: u8 = 0;

async fn started(world: &Path) -> (Instance, TestClient) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let config = format!("{WORLD}path = {:?}\n", world.display());
    let instance = plugins::start(&dir, &config).await;
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

/// Whether the golem shows that it weathered and what it does.
fn weathered(seen: &[Other]) -> bool {
    let last = |index| {
        let golem = spawned(seen, "copper_golem").first().copied()?;
        seen.iter().rev().find_map(|o| match o {
            Other::Described { id, values } if *id == golem => {
                values.iter().find(|v| v.0 == index).map(|v| &v.1)
            }
            _ => None,
        })
    };
    matches!(
        last(WEATHER),
        Some(EntityDataValue::WeatheringCopperState { value }) if value.0 == 2
    ) && matches!(
        last(DOES),
        Some(EntityDataValue::CopperGolemState { value }) if value.0 == 3
    )
}

/// Whether the golem holds a diamond.
fn holds_diamond(seen: &[Other]) -> bool {
    let golem = spawned(seen, "copper_golem").first().copied();
    seen.iter().any(|o| {
        matches!(o, Other::Equipped { id, slots }
            if Some(*id) == golem && slots.contains(&(MAIN_HAND, Some(item("diamond")))))
    })
}

#[tokio::test]
async fn a_golem_keeps_what_it_is_handed_and_shows_that_it_weathered() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let (instance, mut ann) = started(&world).await;
    scene::summon(&instance, "copper_golem", [1.5, 63.0, 2.5], "");
    let mut seen = next(&mut ann, |s| !spawned(s, "copper_golem").is_empty()).await;
    scene::give(&instance, "Ann", "diamond", 1);
    let before = seen.clone();
    seen.extend(
        next(&mut ann, |s| {
            holds_diamond(&[before.as_slice(), s].concat())
        })
        .await,
    );
    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "feather", 1);
    let before = seen.clone();
    seen.extend(next(&mut ann, |s| weathered(&[before.as_slice(), s].concat())).await);

    // With nothing in Ann's hand the plugin says nothing, so what shows is what was saved.
    scene::clear(&instance, "Ann");
    // A player who leaves before the clear has run keeps the feather, and the stick then goes
    // to another slot. Commands run in turn, so the clear has run once the armor stand shows.
    scene::summon(&instance, "armor_stand", [3.0, 63.0, 3.0], "");
    next(&mut ann, |s| !spawned(s, "armor_stand").is_empty()).await;
    drop(ann);
    instance.shutdown().await;
    let (instance, mut ann) = started(&world).await;
    let mut seen = next(&mut ann, |s| weathered(s) && holds_diamond(s)).await;

    // A mob's gear drops by chance, but what it keeps drops for certain.
    scene::give(&instance, "Ann", "stick", 1);
    let before = seen.clone();
    seen.extend(
        next(&mut ann, |s| {
            dropped(&[before.as_slice(), s].concat()).contains(&item("diamond"))
        })
        .await,
    );
    instance.shutdown().await;
}
