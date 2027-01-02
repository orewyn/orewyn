//! The iron golem of a plugin's world (`test:herd`): a client gets the entity event of each
//! gesture that its mind asks for.

use crate::common::scene;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common::plugins;
use crate::common::worlds::{join, until};
use crate::mobs_hurt::{next, spawned};

const WORLD: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
    game-mode = \"creative\"\ngenerator = \"test:flat\"\nphysics = \"vanilla:physics\"\n\
    mobs = \"test:herd\"\nspawn = [0.5, 63.0, 0.5]\n";

/// The entity events of an iron golem's attack, and of the start and end of its offer.
const ATTACK: i8 = 4;
const OFFER: i8 = 11;
const TAKE_BACK: i8 = 34;
/// That of a ravager's roar, which a golem does not have.
const ROAR: i8 = 69;

/// Has Ann hold only `item`, and waits until the golem shows `event`.
async fn shows(
    instance: &orewyn::instance::Instance,
    ann: &mut TestClient,
    item: &str,
    golem: i32,
    event: i8,
) -> Vec<Other> {
    scene::clear(instance, "Ann");
    scene::stack(instance, "Ann", item);
    next(ann, |s| s.contains(&Other::Signalled(golem, event))).await
}

#[tokio::test]
async fn a_client_sees_the_gestures_that_the_mind_of_a_golem_asks_for() {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let instance = plugins::start(&dir, WORLD).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    scene::summon(&instance, "iron_golem", [1.5, 63.0, 2.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "iron_golem").is_empty()).await;
    let golem = spawned(&seen, "iron_golem")[0];

    // A golem told to roar shows nothing.
    scene::give(&instance, "Ann", "bone", 1);
    let told = |s: &Seen| matches!(s, Seen::LevelEvent(1025, ..));
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let heard = until(&mut ann, read, |got| got.iter().any(told)).await;
    assert!(heard.iter().any(told), "{heard:?}");
    let mut seen = Vec::new();
    for (item, event) in [("stick", ATTACK), ("poppy", OFFER), ("feather", TAKE_BACK)] {
        seen.extend(shows(&instance, &mut ann, item, golem, event).await);
    }
    assert!(!seen.contains(&Other::Signalled(golem, ROAR)), "{seen:#?}");
    instance.shutdown().await;
}
