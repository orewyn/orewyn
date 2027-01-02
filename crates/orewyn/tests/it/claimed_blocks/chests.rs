//! A chest that a claim puts on a mob: `test:loader` does for a lodestone what a plugin does
//! for its dispenser ([ADR-4094](../../../../../docs/adr/ADR-4094-a-block-hook-puts-a-chest-on-a-mob.md)).

use orewyn::tools::testclient::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_hurt::spawned;
use common::building::{joined, passes, world};
use common::plugins;
use common::worlds::watch;

/// Where the metadata of a donkey says that it carries a chest.
const CARRIES: u8 = 19;

fn loaded(seen: &[Other], id: i32) -> bool {
    seen.iter().any(|o| match o {
        Other::Described { id: of, values } if *of == id => values.iter().any(|(index, v)| {
            *index == CARRIES && matches!(v, EntityDataValue::Boolean { value: true })
        }),
        _ => false,
    })
}

#[tokio::test]
async fn a_plugin_puts_a_chest_on_a_tamed_donkey_and_learns_whether_it_took_it() {
    let dir = plugins::packages_of(&["orewyn_test_flat", "orewyn_test_loader"]);
    let instance = plugins::start(&dir, &world("creative", 0.5, None)).await;
    let mut bob: TestClient = joined(&instance, "Bob").await;
    let mut donkeys = Vec::new();
    for (x, data) in [(2, "{Tame:1b}"), (6, "{}")] {
        instance.command(&format!("setblock {x} 63 2 lodestone"));
        instance.command(&format!("summon donkey {}.5 63 2.5 {data}", x + 1));
        let seen = watch(&instance, &mut bob, |got| {
            !spawned(got, "donkey").is_empty()
        })
        .await;
        donkeys.push(spawned(&seen, "donkey")[0]);
    }
    passes(&mut bob, [6, 63, 2], "lodestone").await;

    let power = |x: i32, block: &str| instance.command(&format!("setblock {x} 63 1 {block}"));
    power(2, "redstone_block");
    let seen = watch(&instance, &mut bob, |got| loaded(got, donkeys[0])).await;
    assert!(loaded(&seen, donkeys[0]), "{seen:?}");
    passes(&mut bob, [2, 64, 2], "gold_block").await;
    // It has one now.
    power(2, "air");
    power(2, "redstone_block");
    passes(&mut bob, [2, 64, 2], "iron_block").await;
    // A wild one takes none.
    power(6, "redstone_block");
    passes(&mut bob, [6, 64, 2], "iron_block").await;
    instance.shutdown().await;
}
