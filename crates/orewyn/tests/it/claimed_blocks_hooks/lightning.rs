//! Claimed blocks that lightning strikes: the plugin that takes the strike keeps the core from
//! cleaning the copper.

use crate::common::building::{passes, state_of};
use crate::common::scene;
use crate::common::worlds::stays;

use super::{ABOVE, AT, set, start};

#[tokio::test]
async fn a_plugin_takes_the_strike_on_its_copper_or_leaves_it_to_the_core() {
    // The test plugin takes a strike on weathered copper alone.
    for (block, after) in [
        ("weathered_copper", "weathered_copper"),
        ("exposed_copper", "copper_block"),
    ] {
        let (_dir, instance, mut ann) = start(block, "\"lightning-strike\"").await;
        // A random tick would age the copper.
        scene::gamerule(&instance, "random_tick_speed", 0);
        set(&instance, AT, block);
        passes(&mut ann, AT, block).await;
        scene::summon(&instance, "lightning_bolt", [2.5, 64.0, 3.5], "");
        passes(&mut ann, ABOVE, "lapis_block").await;
        let [x, y, z] = AT;
        let expected = state_of(after);
        passes(&mut ann, AT, after).await;
        stays(&mut ann, 500, |c| c.block_at(x, y, z) == expected).await;
        instance.shutdown().await;
    }
}
