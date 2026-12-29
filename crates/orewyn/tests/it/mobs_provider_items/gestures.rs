//! The iron golem of a plugin's world (`test:herd`): a client gets the entity event of each
//! gesture that its mind asks for.

use std::time::Duration;

use orewyn::tools::testclient::{Other, TestClient};

use crate::common::clock::InGame as _;
use crate::common::plugins;
use crate::common::worlds::join;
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
    instance.command("clear Ann");
    instance.command(&format!("give Ann {item}"));
    next(ann, |s| s.contains(&Other::Signalled(golem, event))).await
}

#[tokio::test]
async fn a_client_sees_the_gestures_that_the_mind_of_a_golem_asks_for() {
    let dir = plugins::packages_of(&["orewyn_test_flat", "orewyn_test_herd"]);
    let instance = plugins::start(&dir, WORLD).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    instance.command("summon iron_golem 1.5 63 2.5");
    let seen = next(&mut ann, |s| !spawned(s, "iron_golem").is_empty()).await;
    let golem = spawned(&seen, "iron_golem")[0];

    // A golem told to roar shows nothing.
    instance.command("give Ann bone");
    let mut seen = ann.others_in(Duration::from_secs(1)).await.unwrap();
    for (item, event) in [("stick", ATTACK), ("poppy", OFFER), ("feather", TAKE_BACK)] {
        seen.extend(shows(&instance, &mut ann, item, golem, event).await);
    }
    assert!(!seen.contains(&Other::Signalled(golem, ROAR)), "{seen:#?}");
    instance.shutdown().await;
}
