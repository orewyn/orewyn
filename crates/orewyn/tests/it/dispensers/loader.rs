//! A chest that a claim puts on a mob: `test:loader` does for a lodestone what a plugin does
//! for its dispenser ([ADR-4094](../../../../../docs/adr/ADR-4094-a-block-hook-puts-a-chest-on-a-mob.md)).

use orewyn::tools::testclient::TestClient;

use super::gear::loaded;
use crate::common::building::{joined, passes, world};
use crate::common::worlds::watch;
use crate::common::{plugins, scene};
use crate::mobs_hurt::spawned;

#[tokio::test]
async fn a_plugin_puts_a_chest_on_a_tamed_donkey_and_learns_whether_it_took_it() {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_loader",
    ]));
    let instance = plugins::start(&dir, &world("creative", 0.5, None)).await;
    let mut bob: TestClient = joined(&instance, "Bob").await;
    let mut donkeys = Vec::new();
    for (x, data) in [(2, "{Tame:1b}"), (6, "{}")] {
        scene::block(&instance, [x, 63, 2], "lodestone");
        let at = [f64::from(x) + 1.5, 63.0, 2.5];
        scene::summon(&instance, "donkey", at, data);
        let seen = watch(&instance, &mut bob, |got| {
            !spawned(got, "donkey").is_empty()
        })
        .await;
        donkeys.push(spawned(&seen, "donkey")[0]);
    }
    passes(&mut bob, [6, 63, 2], "lodestone").await;

    let power = |x: i32, block: &str| scene::block(&instance, [x, 63, 1], block);
    power(2, "redstone_block");
    let seen = watch(&instance, &mut bob, |got| loaded(got, donkeys[0])).await;
    assert!(loaded(&seen, donkeys[0]), "{seen:?}");
    passes(&mut bob, [2, 64, 2], "gold_block").await;
    // It has one now.
    power(2, "air");
    scene::block(&instance, [2, 64, 2], "air");
    power(2, "redstone_block");
    passes(&mut bob, [2, 64, 2], "iron_block").await;
    // A wild one takes none.
    power(6, "redstone_block");
    passes(&mut bob, [6, 64, 2], "iron_block").await;
    instance.shutdown().await;
}
