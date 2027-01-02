//! What a set of a plugin touches in the blocks of the core reacts as it does natively: sand
//! falls, water flows in, a flower breaks and a chest stays. Two equal builds stand side by
//! side; `/setblock` empties one and `test:crops` the other
//! ([ADR-0561](../../../../../docs/adr/ADR-0561-plugins-give-blocks-their-behaviour.md)).

use crate::common::clock;
use orewyn::tools::testclient::TestClient;

use crate::common::building::{joined, passes, place, start_plugins, world};
use crate::common::logs;
use crate::common::movement::PATIENCE;
use crate::common::plugins::stage;
use crate::common::scene;
use crate::common::worlds::seen;

/// The x of the build that the core empties, and of the one that the plugin empties.
const NATIVE: i32 = -12;
const PLUGIN: i32 = 12;

/// The two blocks of dirt that go, from the x of their build.
const EMPTIED: [[i32; 3]; 2] = [[0, 63, 3], [0, 63, 7]];

/// The blocks of the build at `x0` as the client sees them.
fn read(client: &TestClient, x0: i32) -> Vec<Option<u32>> {
    let mut all = Vec::new();
    for x in -3..=3 {
        for y in 63..=65 {
            for z in 1..=9 {
                all.push(client.block_at(x0 + x, y, z));
            }
        }
    }
    all
}

/// Waits until both builds look the same and go on to for a second. One may be a few ticks
/// ahead of the other while the water still flows.
async fn alike(ann: &mut TestClient) {
    let deadline = clock::now() + PATIENCE;
    let mut same = 0;
    while same < 10 {
        let (native, plugin) = (read(ann, NATIVE), read(ann, PLUGIN));
        same = if native == plugin { same + 1 } else { 0 };
        assert!(clock::now() < deadline, "{native:?} is not {plugin:?}");
        seen(ann, 100).await;
    }
}

#[tokio::test]
async fn a_set_of_a_plugin_moves_the_blocks_of_the_core_as_a_native_one_does() {
    logs::capture();
    let manifest = "id = \"test:crops\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:blocks/write\", \"host:log/write\", \"host:players/state\", \"host:display/write\", \"host:progress/write\"]\n\
         [blocks]\n\"minecraft:dirt\" = [\"use\"]\n\
         [events.\"orewyn:block/grow\"]\nsets = [\"cancel\"]\n"
        .to_owned();
    let dir = scene::add(stage(&[("orewyn_test_crops", &[manifest])]));
    let extra = format!(
        "{}[tick]\nrandom-tick-speed = 0\n",
        world("creative", 0.5, None)
    );
    let instance = start_plugins(&dir, &extra).await;
    let mut ann = joined(&instance, "Ann").await;
    for x0 in [NATIVE, PLUGIN] {
        for (at, block) in [
            ([0, 63, 3], "dirt"),
            ([0, 64, 3], "sand"),
            ([1, 63, 3], "water"),
            ([-1, 63, 3], "chest"),
            ([0, 63, 7], "dirt"),
            ([0, 64, 7], "dandelion"),
        ] {
            let [x, y, z] = at;
            scene::block(&instance, [x0 + x, y, z], block);
        }
    }
    passes(&mut ann, [PLUGIN, 64, 7], "dandelion").await;
    // The water has spread as far as it goes before the dirt is taken away.
    for x0 in [NATIVE, PLUGIN] {
        passes(&mut ann, [x0 + 8, 63, 3], "water[level=7]").await;
    }
    alike(&mut ann).await;
    let before = read(&ann, PLUGIN);
    // Within reach of the two blocks of the plugin's build.
    scene::teleport(&instance, "Ann", [f64::from(PLUGIN) + 0.5, 66.0, 5.5]);
    seen(&mut ann, 1000).await;
    for (sequence, [x, y, z]) in (1..).zip(EMPTIED) {
        instance.command(&format!("setblock {} {y} {z} air", NATIVE + x));
        place(&mut ann, "flint", [PLUGIN + x, y, z], sequence).await;
    }
    passes(&mut ann, [PLUGIN, 63, 3], "sand").await;
    passes(&mut ann, [PLUGIN, 64, 7], "air").await;
    // The water flows in where the second block of dirt was.
    for x0 in [NATIVE, PLUGIN] {
        passes(&mut ann, [x0, 63, 7], "water[level=5]").await;
    }
    alike(&mut ann).await;
    assert_ne!(read(&ann, PLUGIN), before);
    instance.shutdown().await;
}
