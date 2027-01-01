//! Claimed blocks that a projectile hits: the plugin says what happens, and the core's rule for
//! the block does not run.

use crate::common::building::{passes, state_of};
use crate::common::scene;
use crate::common::worlds::stays;

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use super::{ABOVE, AT, logged, set, start};
use crate::common::plugins::Dir;

/// Starts with `block` claimed and lets a dispenser west of it throw a snowball at it.
async fn hit(block: &str) -> (Dir, Instance, TestClient) {
    let (dir, instance, mut ann) = start(block, "\"projectile-hit\"").await;
    let [x, y, z] = AT;
    // A random tick would grow a chorus flower into a plant.
    scene::gamerule(&instance, "random_tick_speed", 0);
    // A chorus flower stands on end stone alone.
    set(&instance, [x, y - 1, z], "end_stone");
    set(&instance, AT, block);
    passes(&mut ann, AT, block).await;
    let dispenser = "dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:snowball\",count:1}]}";
    set(&instance, [x - 1, y, z], dispenser);
    set(&instance, [x - 2, y, z], "redstone_block");
    passes(&mut ann, ABOVE, "lapis_block").await;
    logged(&mut ann, "struck by snowball on 4").await;
    (dir, instance, ann)
}

#[tokio::test]
async fn a_plugin_breaks_and_primes_the_claimed_block_that_a_projectile_hits() {
    // The core would leave both: amethyst chimes, and only a burning projectile primes TNT.
    for block in ["amethyst_block", "tnt"] {
        let (_dir, instance, mut ann) = hit(block).await;
        passes(&mut ann, AT, "air").await;
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn the_claim_takes_the_place_of_the_rule_of_the_core() {
    // The core would break a chorus flower that a snowball hits.
    let (_dir, instance, mut ann) = hit("chorus_flower").await;
    let [x, y, z] = AT;
    let flower = state_of("chorus_flower");
    stays(&mut ann, 800, |c| c.block_at(x, y, z) == flower).await;
    instance.shutdown().await;
}
