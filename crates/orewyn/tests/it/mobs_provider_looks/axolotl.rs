//! Axolotls run by the plugin of a world's mobs (`test:herd`): a client sees them swim and
//! walk, live both in water and out of it, play dead, show the variant that they have, and
//! breed on buckets of tropical fish that leave their water.

use std::path::Path;
use std::time::{Duration, Instant};

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::building::{inventory, item, state};
use common::plugins;
use common::worlds::{join, others_until};

/// The indices of the variant of an axolotl and of whether it plays dead.
const VARIANT: u8 = 18;
const PLAYING_DEAD: u8 = 19;
/// The numbers of the gold and the blue variant.
const GOLD: i32 = 2;
const BLUE: i32 = 4;
/// The inventory slot of the first hotbar slot.
const HELD: usize = 36;

pub(super) async fn started(mode: &str, world: &Path) -> (Instance, TestClient) {
    let dir = plugins::packages_of(&["orewyn_test_flat", "orewyn_test_herd"]);
    let config = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"{mode}\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
         spawn = [0.5, 63.0, 0.5]\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
        world.display()
    );
    let instance = plugins::start(&dir, &config).await;
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

/// Fills a pool in the ground east of the spawn, and waits until the client has its water.
pub(super) async fn pool(instance: &Instance, client: &mut TestClient) {
    instance.command("fill 3 60 -2 7 62 14 water");
    let deadline = Instant::now() + Duration::from_secs(30);
    while client.block_at(5, 61, 0) != state("water") {
        assert!(Instant::now() < deadline, "the pool was not filled");
        client.seen_for(Duration::from_millis(100)).await.unwrap();
    }
}

/// Waits until the hand of the client holds a water bucket, which feeding `mob` leaves.
async fn water_left(client: &mut TestClient, mob: i32) {
    let deadline = Instant::now() + Duration::from_secs(30);
    let water = Some(item("water_bucket"));
    let mut seen = Vec::new();
    while inventory(&seen).and_then(|s| s.at(HELD)).map(|s| s.item) != water {
        assert!(Instant::now() < deadline, "{mob} left no water: {seen:#?}");
        seen.extend(client.seen_for(Duration::from_millis(100)).await.unwrap());
    }
}

/// Where the mob was last told to be.
pub(super) fn at(seen: &[Other], mob: i32) -> Option<(f64, f64, f64)> {
    seen.iter().rev().find_map(|o| match o {
        Other::Moved { id, position, .. } if *id == mob => Some(*position),
        _ => None,
    })
}

/// The variant and whether it plays dead, as the client was last told.
fn looks(seen: &[Other], mob: i32) -> (Option<i32>, bool) {
    let last = |index| {
        seen.iter().rev().find_map(|o| match o {
            Other::Described { id, values } if *id == mob => {
                values.iter().find(|v| v.0 == index).map(|v| &v.1)
            }
            _ => None,
        })
    };
    let variant = match last(VARIANT) {
        Some(EntityDataValue::Int { value }) => Some(value.0),
        _ => None,
    };
    let dead = matches!(
        last(PLAYING_DEAD),
        Some(EntityDataValue::Boolean { value: true })
    );
    (variant, dead)
}

#[tokio::test]
async fn an_axolotl_swims_and_walks_and_lives_in_water_and_out_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started("creative", &dir.path().join("world")).await;
    instance.command("summon axolotl -2.5 63 0.5");
    let mut seen = next(&mut ann, |s| spawned(s, "axolotl").len() == 1).await;
    let walker = spawned(&seen, "axolotl")[0];
    // The mob shows that the chunks are there to be filled.
    pool(&instance, &mut ann).await;
    instance.command("summon axolotl 5.5 61 0.5");
    let before = seen.clone();
    seen.extend(
        others_until(&mut ann, |got| {
            spawned(&[&before, got].concat(), "axolotl").len() == 2
        })
        .await,
    );
    let swimmer = spawned(&seen, "axolotl")[1];
    // Longer than a land mob lasts under water, or a fish out of it.
    let quiet = ann.others_for(Duration::from_secs(22)).await.unwrap();
    let harmed = quiet.iter().any(|o| match o {
        Other::Damaged(_) => true,
        Other::Removed(ids) => ids.contains(&walker) || ids.contains(&swimmer),
        _ => false,
    });
    assert!(!harmed, "{quiet:#?}");

    instance.command("give Ann compass");
    let gone_south = |got: &[Other]| {
        let far = |mob| at(got, mob).is_some_and(|p| p.2 > 2.0);
        far(walker) && far(swimmer)
    };
    let moved = next(&mut ann, gone_south).await;
    let on_land = at(&moved, walker).unwrap();
    assert!((on_land.1 - 63.0).abs() < 0.1, "{on_land:?}");
    // It stays up in the pool, whose floor is at 60.
    let in_pool = at(&moved, swimmer).unwrap();
    assert!(in_pool.1 > 60.5, "{in_pool:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_axolotl_plays_dead_and_keeps_the_variant_that_it_has() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started("creative", &dir.path().join("world")).await;
    instance.command("summon axolotl 2.5 63 2.5");
    let mut seen = next(&mut ann, |s| spawned(s, "axolotl").len() == 1).await;
    let plain = spawned(&seen, "axolotl")[0];
    instance.command("summon axolotl -2.5 63 2.5 {Variant:2}");
    let before = seen.clone();
    seen.extend(
        others_until(&mut ann, |got| {
            spawned(&[&before, got].concat(), "axolotl").len() == 2
        })
        .await,
    );
    let gold = spawned(&seen, "axolotl")[1];

    instance.command("give Ann feather");
    let both = |got: &[Other]| {
        let all = [seen.as_slice(), got].concat();
        looks(&all, plain) == (Some(BLUE), true) && looks(&all, gold) == (Some(GOLD), true)
    };
    next(&mut ann, both).await;

    // One who joins later sees the same.
    let (mut bob, _) = join(&instance, "Bob").await;
    next(&mut bob, |got| {
        let shows = |variant| {
            spawned(got, "axolotl")
                .iter()
                .any(|&mob| looks(got, mob) == (Some(variant), true))
        };
        shows(BLUE) && shows(GOLD)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn two_axolotls_fed_tropical_fish_breed_and_the_water_stays() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started("survival", &dir.path().join("world")).await;
    instance.command("summon axolotl 1.5 63 1.5");
    instance.command("summon axolotl 1.5 63 -0.5");
    let seen = next(&mut ann, |s| spawned(s, "axolotl").len() == 2).await;
    let parents = spawned(&seen, "axolotl");
    for parent in &parents {
        instance.command("clear Ann");
        instance.command("give Ann tropical_fish_bucket");
        ann.seen_for(Duration::from_millis(500)).await.unwrap();
        ann.use_entity(*parent, InteractionHand::MainHand)
            .await
            .unwrap();
        water_left(&mut ann, *parent).await;
    }
    // Who joins now sees the baby beside its parents.
    let (mut bob, _) = join(&instance, "Bob").await;
    next(&mut bob, |got| spawned(got, "axolotl").len() == 3).await;
    instance.shutdown().await;
}
