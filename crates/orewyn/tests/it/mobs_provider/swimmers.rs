//! Swimming mobs run by the plugin of a world's mobs (`test:herd`): a client sees guardians,
//! turtles, frogs, tadpoles and nautiluses move in water and on land, and sees whom a
//! guardian's beam and a frog's tongue reach.

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::common::clock::InGame;
use crate::mobs_hurt::{next, spawned};
use crate::mobs_provider_looks::at;
use common::building::state;
use common::plugins;
use common::worlds::join;

const KINDS: [&str; 7] = [
    "guardian",
    "elder_guardian",
    "turtle",
    "frog",
    "tadpole",
    "nautilus",
    "zombie_nautilus",
];

async fn started() -> (Instance, TestClient, i32) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
         game-mode = \"creative\"\ngenerator = \"test:flat\"\nphysics = \"vanilla:physics\"\n\
         mobs = \"test:herd\"\nspawn = [0.5, 63.0, 0.5]\n";
    let instance = plugins::start(&dir, config).await;
    let (ann, joined) = join(&instance, "Ann").await;
    (instance, ann, joined.entity_id)
}

/// The network ID of each of `KINDS` among what was seen.
fn all_of(seen: &[Other]) -> Option<Vec<i32>> {
    let one = |kind| spawned(seen, kind).first().copied();
    KINDS.iter().map(|kind| one(kind)).collect()
}

#[tokio::test]
async fn each_swims_where_its_mind_drives_it_and_points_at_whom_it_says() {
    let (instance, mut ann, ann_id) = started().await;
    // A pool east of the spawn, four blocks deep, with its floor at 59.
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while ann.block_at(24, 61, 0) != state("water") {
        assert!(clock::now() < deadline, "the pool was not filled");
        // Again, as a fill needs its chunks loaded.
        scene::fill(&instance, [3, 59, -2], [25, 62, 14], "water");
        seen.extend(ann.others_in(Duration::from_secs(1)).await.unwrap());
    }
    for (x, kind) in [4, 7, 10, 13, 16, 19, 22].into_iter().zip(KINDS) {
        scene::summon(&instance, kind, [f64::from(x) + 0.5, 60.0, 0.5], "");
    }
    let before = seen.clone();
    let more =
        common::worlds::others_until(&mut ann, |got| all_of(&[&before, got].concat()).is_some())
            .await;
    seen.extend(more);
    let mobs = all_of(&seen).unwrap();

    scene::give(&instance, "Ann", "compass", 1);
    let before = seen.clone();
    let south = next(&mut ann, |s| {
        let got = [&before, s].concat();
        mobs.iter().all(|&m| at(&got, m).is_some_and(|p| p.2 > 2.0))
    })
    .await;
    seen.extend(south);
    for (&mob, kind) in mobs.iter().zip(KINDS) {
        // Held up in the water, none on the floor or thrown out.
        let (_, y, _) = at(&seen, mob).unwrap();
        assert!(y > 59.5 && y < 63.0, "{kind} at {y}");
    }

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "bamboo", 1);
    let [guardian, elder, frog] = [mobs[0], mobs[1], mobs[3]];
    let points = |got: &[Other], mob, index, value: EntityDataValue| {
        got.iter().any(|o| match o {
            Other::Described { id, values } if *id == mob => {
                values.contains(&(index, value.clone()))
            }
            _ => false,
        })
    };
    let beam = EntityDataValue::Int {
        value: VarInt(ann_id),
    };
    let tongue = EntityDataValue::OptionalUnsignedInt {
        value: VarInt(ann_id + 1),
    };
    next(&mut ann, |s| {
        points(s, guardian, 17, beam.clone())
            && points(s, elder, 17, beam.clone())
            && points(s, frog, 19, tongue.clone())
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn on_land_they_walk_or_flop_and_only_the_nautilus_dries_out() {
    let (instance, mut ann, _) = started().await;
    for (x, kind) in [-14, -11, -8, -5, -2, 2, 5].into_iter().zip(KINDS) {
        scene::summon(&instance, kind, [f64::from(x) + 0.5, 63.0, 3.5], "");
    }
    let seen = next(&mut ann, |s| all_of(s).is_some()).await;
    let mobs = all_of(&seen).unwrap();
    let [guardian, turtle, frog, tadpole, nautilus, zombie] = [0, 2, 3, 4, 5, 6].map(|n| mobs[n]);
    scene::give(&instance, "Ann", "compass", 1);
    let harmed = |got: &[Other], mob| {
        got.iter()
            .any(|o| matches!(o, Other::Damaged(id) if *id == mob))
    };
    let before = seen.clone();
    // Until the nautilus dried out and the tadpole suffocated, which takes a fish's time.
    let after = next(&mut ann, |s| {
        let got = [&before, s].concat();
        let south = |mob| at(&got, mob).is_some_and(|p| p.2 > 5.0);
        let flopped = got.iter().any(|o| match o {
            Other::Moved { id, position, .. } => *id == guardian && position.1 > 63.3,
            _ => false,
        });
        [turtle, frog, nautilus, zombie].into_iter().all(south)
            && flopped
            && harmed(&got, nautilus)
            && harmed(&got, tadpole)
    })
    .await;
    let seen = [seen, after].concat();
    for mob in [guardian, turtle, frog, zombie] {
        assert!(!harmed(&seen, mob), "{mob} was harmed");
    }
    instance.shutdown().await;
}
