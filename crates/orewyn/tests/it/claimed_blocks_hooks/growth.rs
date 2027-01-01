//! Bone meal and whole trees on claimed blocks, and what a plugin that asks for them hears.

use crate::common::building::{assert_blocks, passes, place, state_of};
use crate::common::scene;

use super::{ABOVE, AT, logged, set, start};

#[tokio::test]
async fn bone_meal_of_a_hand_reaches_the_plugin_that_claims_it() {
    let (_dir, instance, mut ann) = start("sponge", "\"bone-meal\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, AT, "sponge").await;
    place(&mut ann, "bone_meal", AT, 1).await;
    passes(&mut ann, ABOVE, "waxed_copper_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn bone_meal_of_a_dispenser_reaches_the_plugin_that_claims_it() {
    let (_dir, instance, mut ann) = start("sponge", "\"bone-meal\"").await;
    set(&instance, AT, "sponge");
    let dispenser = "dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:bone_meal\",count:1}]}";
    set(&instance, [1, 63, 3], dispenser);
    set(&instance, [0, 63, 3], "redstone_block");
    passes(&mut ann, ABOVE, "waxed_copper_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn bone_meal_of_a_plugin_reaches_the_plugin_that_claims_it() {
    let (_dir, instance, mut ann) = start("sponge", "\"use\", \"bone-meal\"").await;
    set(&instance, AT, "sponge");
    passes(&mut ann, AT, "sponge").await;
    place(&mut ann, "emerald", AT, 1).await;
    passes(&mut ann, ABOVE, "waxed_copper_block").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn grow_tree_of_a_plugin_reaches_the_plugin_that_claims_it() {
    let (_dir, instance, mut ann) = start("oak_sapling", "\"use\", \"grow-tree\"").await;
    // A random tick of the core would age the sapling.
    scene::gamerule(&instance, "random_tick_speed", 0);
    set(&instance, [2, 62, 3], "dirt");
    set(&instance, AT, "oak_sapling");
    passes(&mut ann, AT, "oak_sapling").await;
    place(&mut ann, "apple", AT, 1).await;
    passes(&mut ann, ABOVE, "oxidized_copper").await;
    logged(&mut ann, "grew: Ok(true)").await;
    // The core grew no tree.
    assert_blocks(&ann, &[(AT, state_of("oak_sapling"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_hears_that_nothing_grew() {
    for item in ["emerald", "apple"] {
        let (_dir, instance, mut ann) = start("sponge", "\"use\"").await;
        set(&instance, AT, "sponge");
        passes(&mut ann, AT, "sponge").await;
        place(&mut ann, item, AT, 1).await;
        logged(&mut ann, "grew: Ok(false)").await;
        instance.shutdown().await;
    }
}
