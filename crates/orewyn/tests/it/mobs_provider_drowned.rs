//! Drowned run by the plugin of a world's mobs (`test:herd`): a client sees them swim, walk on
//! land and on the floor of water, and throw a trident that hurts and kills in their name.

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{EntityDataValue, Pose};
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use crate::common::fights::fight;
use crate::mobs_hurt::{next, spawned};
use crate::mobs_provider_looks::at;
use common::building::{joined, state};
use common::plugins;
use common::worlds::no_others_for;

/// The metadata index of the pose.
const POSE: u8 = 6;

async fn started(mode: &str) -> (Instance, TestClient) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let config = format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"{mode}\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
         spawn = [0.5, 63.0, 0.5]\n"
    );
    let instance = plugins::start(&dir, &config).await;
    // `fill` is refused while a chunk of its box is not loaded, and it is asked for only once.
    let ann = joined(&instance, "Ann").await;
    // The sun burns a drowned out of water.
    scene::time(&instance, 13000);
    (instance, ann)
}

fn swims(seen: &[Other], mob: i32) -> bool {
    let pose = seen.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == mob => values.iter().find(|v| v.0 == POSE),
        _ => None,
    });
    matches!(
        pose,
        Some((
            _,
            EntityDataValue::Pose {
                value: Pose::Swimming
            }
        ))
    )
}

#[tokio::test]
async fn a_drowned_swims_and_walks_on_land_and_on_the_floor_of_water() {
    let (instance, mut ann) = started("creative").await;
    scene::summon(&instance, "drowned", [-2.5, 63.0, 0.5], "");
    let mut seen = next(&mut ann, |s| spawned(s, "drowned").len() == 1).await;
    let walker = spawned(&seen, "drowned")[0];
    // A pool east of the spawn, four blocks deep, with its floor at 59.
    scene::fill(&instance, [3, 59, -2], [7, 62, 30], "water");
    let deadline = clock::now() + Duration::from_secs(30);
    while ann.block_at(5, 61, 0) != state("water") {
        assert!(clock::now() < deadline, "the pool was not filled");
        seen.extend(ann.others_in(Duration::from_millis(100)).await.unwrap());
    }
    scene::summon(&instance, "drowned", [5.5, 60.0, 0.5], "");
    let before = seen.clone();
    seen.extend(
        common::worlds::others_until(&mut ann, |got| {
            spawned(&[&before, got].concat(), "drowned").len() == 2
        })
        .await,
    );
    let swimmer = spawned(&seen, "drowned")[1];
    // Longer than a land mob lasts under water.
    let harmed = |o: &Other| matches!(o, Other::Damaged(id) if *id == walker || *id == swimmer);
    let quiet = no_others_for(&mut ann, 22_000, harmed).await;

    scene::give(&instance, "Ann", "compass", 1);
    let gone_south = |got: &[Other]| {
        let far = |mob| at(got, mob).is_some_and(|p| p.2 > 2.0);
        far(walker) && far(swimmer) && swims(got, swimmer)
    };
    // All that was seen, as a pose is only told when it changes.
    let mut moved = [seen, quiet].concat();
    moved.extend(next(&mut ann, |s| gone_south(&[&moved, s].concat())).await);
    let on_land = at(&moved, walker).unwrap();
    assert!((on_land.1 - 63.0).abs() < 0.1, "{on_land:?}");
    assert!(!swims(&moved, walker));
    let in_pool = at(&moved, swimmer).unwrap();
    assert!(in_pool.1 > 59.5, "{in_pool:?}");

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "stick", 1);
    let from = at(&moved, swimmer).unwrap().2;
    let wading = |got: &[Other]| {
        let on_floor = |p: (f64, f64, f64)| (p.1 - 59.0).abs() < 0.05 && p.2 > from + 2.0;
        at(got, swimmer).is_some_and(on_floor) && !swims(got, swimmer)
    };
    moved.extend(next(&mut ann, |s| wading(&[&moved, s].concat())).await);
    instance.shutdown().await;
}

#[tokio::test]
async fn its_trident_flies_and_kills_and_the_death_names_it() {
    let (instance, mut ann) = started("survival").await;
    scene::summon(&instance, "drowned", [1.5, 63.0, 0.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "drowned").is_empty()).await;
    let drowned = spawned(&seen, "drowned")[0];
    scene::teleport(&instance, "Ann", [6.5, 63.0, 0.5]);
    scene::give(&instance, "Ann", "bamboo", 1);

    let flown = next(&mut ann, |s| !spawned(s, "trident").is_empty()).await;
    assert!(!spawned(&flown, "trident").is_empty());
    let seen = fight(&mut ann, |s| s.iter().any(|f| matches!(f, Fought::Died(_)))).await;
    let by_it = |f: &Fought| matches!(f, Fought::Damaged { cause: Some(c), .. } if *c == drowned);
    assert!(seen.iter().any(by_it), "{seen:#?}");
    let died = Fought::Died("death.attack.trident(Ann,Drowned)".to_owned());
    assert!(seen.contains(&died), "{seen:#?}");
    instance.shutdown().await;
}
