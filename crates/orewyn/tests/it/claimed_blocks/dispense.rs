//! A block that a plugin claims for `dispense`: `test:movers` says what a dispenser's shears and
//! glass bottle do to a pumpkin, that it refuses glowstone, and every other item goes its usual way
//! ([ADR-2748](../../../../../docs/adr/ADR-2748-plugins-say-what-a-dispenser-does-to-a-block.md)).

use orewyn::instance::Instance;

use crate::common;
use common::building::{item, joined, providers, state_of, world};
use common::inventory::Player;
use common::plugins::{Dir, config, stage};
use common::scene;
use common::worlds::seen;

const MOVERS: &str = "id = \"test:movers\"\nversion = \"1.0.0\"\n\
     [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:inventory/read\",\n\
     \"host:inventory/write\", \"host:recipes/read\", \"host:log/write\", \"host:entities/write\",\n\
     \"host:players/read\", \"host:progress/write\"]\n\
     [blocks]\n\"minecraft:pumpkin\" = [\"dispense\"]\n";

async fn start(dir: &Dir) -> Instance {
    common::logs::capture();
    let config = config(dir, &world("creative", 0.5, None));
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts")
}

#[tokio::test]
async fn a_plugin_says_what_a_dispenser_does_to_the_block_it_claims() {
    let dir = scene::add(stage(&[("orewyn_test_movers", &[MOVERS.to_owned()])]));
    let instance = start(&dir).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    // Each dispenser faces north at its pumpkin: what it holds, and the block that it leaves.
    let cases = [
        ("shears", 1, "carved_pumpkin"),
        ("glass_bottle", 2, "melon"),
        ("stick", 1, "pumpkin"),
        ("glowstone", 1, "pumpkin"),
    ];
    let x = |i: usize| 2 * i32::try_from(i).unwrap() - 2;
    for (i, (held, count, _)) in cases.iter().enumerate() {
        scene::block(&instance, [x(i), 63, 0], "pumpkin");
        let dispenser = format!(
            "dispenser[facing=north]{{Items:[{{Slot:0b,id:\"minecraft:{held}\",count:{count}}}]}}"
        );
        scene::block(&instance, [x(i), 63, 1], &dispenser);
    }
    seen(&mut ann.client, 500).await;
    for i in 0..cases.len() {
        scene::block(&instance, [x(i), 63, 2], "redstone_block");
    }
    let wanted: Vec<_> = cases
        .iter()
        .enumerate()
        .map(|(i, case)| ([x(i), 63, 0], state_of(case.2)))
        .collect();
    let turned = |p: &Player| {
        let shows = |&([x, y, z], state): &([i32; 3], _)| p.client.block_at(x, y, z) == state;
        wanted.iter().all(shows)
    };
    ann.until(turned).await;

    let held = [
        [Some((item("shears"), 1)), None],
        [
            Some((item("glass_bottle"), 1)),
            Some((item("honey_bottle"), 1)),
        ],
        // The plugin let the stick be, so the dispenser threw it out.
        [None, None],
        // The plugin refused the glowstone, so the dispenser kept it.
        [Some((item("glowstone"), 1)), None],
    ];
    for (i, slots) in held.iter().enumerate() {
        ann.use_on([x(i), 63, 1]).await;
        let found = |p: &Player| {
            let screen = p.open.as_ref()?;
            Some([0, 1].map(|slot| screen.at(slot).map(|s| (s.item, s.count))))
        };
        ann.until(|p| found(p).as_ref() == Some(slots)).await;
        ann.close().await;
    }
    instance.shutdown().await;
}
