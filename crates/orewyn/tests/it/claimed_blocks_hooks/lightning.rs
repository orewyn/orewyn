//! Claimed blocks that lightning strikes: their plugin hears of it, and the core cleans no
//! copper. It powers a rod, also without `vanilla:redstone`.

use crate::common::building::{joined, passes, start_plugins, state_of, world};
use crate::common::scene;
use crate::common::worlds::stays;

use super::{ABOVE, AT, claiming, set, start};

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

/// `test:crops` marks the scheduled tick that ends the pulse with gold.
#[tokio::test]
async fn a_struck_rod_takes_power_and_a_tick_without_vanilla_redstone() {
    let dir =
        claiming("lightning_rod", "\"scheduled-tick\"").toggle("vanilla:redstone", false);
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let mut ann = joined(&instance, "Ann").await;
    set(&instance, AT, "lightning_rod");
    passes(&mut ann, AT, "lightning_rod").await;
    scene::summon(&instance, "lightning_bolt", [2.5, 64.0, 3.5], "");
    passes(&mut ann, AT, "lightning_rod[powered=true]").await;
    passes(&mut ann, ABOVE, "gold_block").await;
    instance.shutdown().await;
}
