//! The hooks of a claimed block that a command sets run before its next set, as vanilla runs
//! a block's placement reaction inside the call that sets it.

use crate::common::building::{joined, passes, start_plugins, state_of, world};
use crate::common::plugins::stage;
use crate::common::scene;
use crate::common::worlds::stays;

use super::{ABOVE, AT, crops};

#[tokio::test]
async fn a_claimed_block_hears_of_its_placing_before_the_next_set() {
    let dir = stage(&[
        ("orewyn_test_crops", &[crops("sponge", "\"placing\"")]),
        ("orewyn_test_scene", &[scene::plugin()]),
    ]);
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let mut ann = joined(&instance, "Ann").await;
    let [[x, y, z], [ax, ay, az]] = [AT, ABOVE];
    // The claimed block, and then stone where its hook marks.
    instance.command(&format!(
        "scene blocks {x} {y} {z} {ax} {ay} {az} minecraft:sponge minecraft:stone"
    ));
    passes(&mut ann, ABOVE, "stone").await;
    // The hook's mark came before the stone, which therefore stays.
    let stone = state_of("stone");
    stays(&mut ann, 500, |ann| ann.block_at(ax, ay, az) == stone).await;
    instance.shutdown().await;
}
