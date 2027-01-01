//! The looks that the plugin of a world's mobs sets (`test:herd`): a client sees the variant,
//! flags, collar and pose change, one that joins later sees them too, they are still there
//! after a restart, and what a type does not have is refused.

mod aviator;
mod axolotl;
mod bat;
mod climber;
mod combat;
mod dolphin;
mod dragon;
mod enderman;
mod fireproof;
mod fox;
mod giant;
mod moods;
mod panda;
mod parrot;
mod shulker;
mod sniffer;
mod strider;

use crate::common::scene;
use std::path::Path;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{EntityDataValue, Pose};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::worlds::join;
use common::{logs, plugins};

const WORLD: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
    game-mode = \"creative\"\ngenerator = \"test:flat\"\nphysics = \"vanilla:physics\"\n\
    mobs = \"test:herd\"\nspawn = [0.5, 63.0, 0.5]\nstorage = \"vanilla:anvil\"\n";

/// The indices of the pose of every entity, the flags of a tamable one, its collar and its
/// variant, whether a creeper is charged, how puffed
/// up a pufferfish is, and the flags of a bat.
const POSE: u8 = 6;
const CHARGED: u8 = 17;
const BAT_FLAGS: u8 = 16;
const PUFF: u8 = 17;
const FLAGS: u8 = 18;
const COLLAR: u8 = 23;
const VARIANT: u8 = 20;
/// Tamed and sitting.
const TAMED_SITS: i8 = 0x05;
/// The dye number of blue.
const BLUE: i32 = 11;

pub(crate) async fn started(world: &Path) -> (Instance, TestClient) {
    let (instance, ann, _) = started_known(world).await;
    (instance, ann)
}

/// [`started`], and the network ID of the player.
async fn started_known(world: &Path) -> (Instance, TestClient, i32) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let config = format!("{WORLD}path = {:?}\n", world.display());
    let instance = plugins::start(&dir, &config).await;
    logs::capture();
    let (ann, joined) = join(&instance, "Ann").await;
    (instance, ann, joined.entity_id)
}

/// Takes what Ann holds, and waits until that is done: a shutdown right after the command
/// can drop it, and the saved Ann would then still hold it.
async fn clear(instance: &Instance, ann: &mut TestClient) {
    instance.command("clear Ann");
    next(ann, |_| {
        logs::has_line(&["Removed", "item(s) from player Ann"])
    })
    .await;
}

/// Where the mob was last told to be.
pub(crate) fn at(seen: &[Other], mob: i32) -> Option<(f64, f64, f64)> {
    seen.iter().rev().find_map(|o| match o {
        Other::Moved { id, position, .. } if *id == mob => Some(*position),
        _ => None,
    })
}

/// The last value that the client was told of at an index of a mob.
fn value(seen: &[Other], mob: i32, index: u8) -> Option<&EntityDataValue> {
    seen.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == mob => {
            values.iter().find(|v| v.0 == index).map(|v| &v.1)
        }
        _ => None,
    })
}

/// Whether the bat, the cat, the creeper, the fox and the pufferfish of `seen` show what the plugin dresses them in.
fn dressed(seen: &[Other]) -> bool {
    let one = |kind| spawned(seen, kind).first().copied();
    let (Some(bat), Some(cat), Some(creeper), Some(fox), Some(puffer)) = (
        one("bat"),
        one("cat"),
        one("creeper"),
        one("fox"),
        one("pufferfish"),
    ) else {
        return false;
    };
    matches!(
        value(seen, bat, BAT_FLAGS),
        Some(EntityDataValue::Byte { value: 1 })
    ) && matches!(
        value(seen, cat, FLAGS),
        Some(EntityDataValue::Byte { value: TAMED_SITS })
    ) && matches!(
        value(seen, cat, COLLAR),
        Some(EntityDataValue::Int { value }) if value.0 == BLUE
    ) && matches!(
        value(seen, cat, VARIANT),
        Some(EntityDataValue::CatVariant { .. })
    ) && matches!(
        value(seen, creeper, CHARGED),
        Some(EntityDataValue::Boolean { value: true })
    ) && matches!(
        value(seen, fox, POSE),
        Some(EntityDataValue::Pose {
            value: Pose::Sleeping
        })
    ) && matches!(
        value(seen, puffer, PUFF),
        Some(EntityDataValue::Int { value }) if value.0 == 2
    )
}

#[tokio::test]
async fn every_client_sees_the_looks_that_the_plugin_set_also_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let (instance, mut ann) = started(&world).await;
    for (kind, x, y) in [
        ("bat", -4.5, 65),
        ("cat", -2.5, 63),
        ("creeper", 1.5, 63),
        ("fox", 3.5, 63),
        ("pufferfish", 7.5, 63),
        ("pig", 5.5, 63),
    ] {
        instance.command(&format!("summon {kind} {x} {y} 2.5"));
    }
    let mut seen = next(&mut ann, |s| !spawned(s, "pig").is_empty()).await;
    instance.command("give Ann feather");
    let before = seen.clone();
    seen.extend(next(&mut ann, |s| dressed(&[before.as_slice(), s].concat())).await);
    // A pig has no wolf's variant, so it keeps its own.
    let refused = "`variant` of a `pig` cannot be that";
    assert!(
        logs::lines().iter().any(|l| l.contains(refused)),
        "{:#?}",
        logs::lines()
    );
    let pig = spawned(&seen, "pig")[0];
    assert_eq!(value(&seen, pig, 19), value(&before, pig, 19), "{seen:#?}");

    // One who joins later sees the same.
    let (mut bob, _) = join(&instance, "Bob").await;
    next(&mut bob, dressed).await;

    // With no feather held, the plugin says nothing, so the looks are what was saved.
    clear(&instance, &mut ann).await;
    drop((ann, bob));
    instance.shutdown().await;
    let (instance, mut ann) = started(&world).await;
    next(&mut ann, dressed).await;
    instance.shutdown().await;
}
