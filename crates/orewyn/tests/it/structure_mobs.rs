//! The mobs that a generator puts into a chunk, as those of structure templates, appear with their new chunk, and one that a plugin's spawn
//! rule looks like appears as the plugin's (ADR-0277).

use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::ShownEntity;

use crate::common;
use common::building::registry_id;
use common::plugins;
use common::worlds::{generated_chunks, join};

/// The test generator puts a villager and a zombie villager into a chunk of a world of seed 4.
/// Players join beside it.
const HAMLET: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\nseed = \"4\"\n\
    game-mode = \"creative\"\nphysics = \"vanilla:physics\"\nspawn = [8.5, 63.0, 8.5]\n\
    generator = \"test:landmarks\"\nlighting = \"vanilla:lighting\"\n";

/// The villager and the zombie villager that a client is told of once the chunks around the
/// spawn exist. `test:mobs` has a rule for a mob that looks like a villager, and none for a
/// zombie villager.
async fn hamlet(on: bool) -> [ShownEntity; 2] {
    let dir = plugins::packages_of(&["orewyn_test_landmarks", "orewyn_test_mobs"])
        .toggle("test:mobs", on);
    let dir = scene::add(dir);
    let instance = Instance::start(&plugins::config(&dir, HAMLET))
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    // A zombie villager that spawns in a cave nearby would be a second one.
    scene::gamerule(&instance, "spawn_mobs", false);
    let (mut ann, _) = join(&instance, "Ann").await;
    generated_chunks(&mut ann).await;
    // One who joins now is told of every mob that is there.
    let (mut bob, _) = join(&instance, "Bob").await;
    bob.others_in(Duration::from_secs(5)).await.unwrap();
    let found = ["villager", "zombie_villager"].map(|name| {
        let kind = registry_id("entity_type", name);
        let of: Vec<_> = bob.entities().filter(|e| e.kind == kind).collect();
        let [one] = of[..] else {
            panic!("one {name}: {of:?}\n{:#?}", common::logs::lines());
        };
        one.clone()
    });
    drop((ann, bob));
    instance.shutdown().await;
    found
}

/// Where the generator put them; they may have walked a little.
fn assert_in_hamlet(mob: &ShownEntity) {
    let (x, _, z) = mob.position;
    assert!(
        (0.0..48.0).contains(&x) && (-16.0..32.0).contains(&z),
        "{mob:?}"
    );
}

#[tokio::test]
async fn the_mobs_of_a_new_chunk_appear_with_it() {
    let [villager, zombie] = hamlet(false).await;
    assert_in_hamlet(&villager);
    assert_in_hamlet(&zombie);
    // Vanilla's own villager shows its profession.
    assert!(!villager.metadata.is_empty(), "{villager:?}");
}

#[tokio::test]
async fn a_mob_that_a_plugin_rule_looks_like_appears_once_as_the_plugins() {
    let [villager, zombie] = hamlet(true).await;
    assert_in_hamlet(&villager);
    assert_in_hamlet(&zombie);
    assert!(villager.metadata.is_empty(), "{villager:?}");
}
