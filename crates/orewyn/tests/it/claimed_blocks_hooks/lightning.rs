//! Claimed blocks that lightning strikes: their plugin hears of it, and the core cleans no
//! copper.

use crate::common::building::{passes, state_of};
use crate::common::scene;
use crate::common::worlds::stays;

use super::{ABOVE, AT, set, start};

#[tokio::test]
async fn a_plugin_hears_of_a_strike_on_its_copper_which_stays_weathered() {
    let (_dir, instance, mut ann) = start("exposed_copper", "\"lightning-strike\"").await;
    // A random tick would age the copper.
    scene::gamerule(&instance, "random_tick_speed", 0);
    set(&instance, AT, "exposed_copper");
    passes(&mut ann, AT, "exposed_copper").await;
    scene::summon(&instance, "lightning_bolt", [2.5, 64.0, 3.5], "");
    passes(&mut ann, ABOVE, "lapis_block").await;
    let [x, y, z] = AT;
    let expected = state_of("exposed_copper");
    stays(&mut ann, 500, |c| c.block_at(x, y, z) == expected).await;
    instance.shutdown().await;
}
