//! The containers that stay shut: under a solid block or a sitting cat, and a shulker box
//! without room for its lid.

use crate::common;
use crate::common::scene;
use crate::common::scene::start;

use super::{PLACED, survivor};
use common::building::{assert_blocks, passes, state_of, world};
use common::inventory::Player;
use common::worlds::entity_kind;
use orewyn::instance::Instance;

const ABOVE: &str = "2 64 0";

/// Uses the block at [`PLACED`], which opens its screen, and closes that.
async fn opens(ann: &mut Player) {
    ann.opened = None;
    ann.use_on(PLACED).await;
    ann.until(|p| p.opened.is_some()).await;
    ann.close().await;
}

/// Uses the block at [`PLACED`], which opens nothing.
async fn shut(ann: &mut Player) {
    ann.opened = None;
    ann.use_on(PLACED).await;
    ann.stays(300, |p| p.opened.is_none()).await;
}

/// Sets `block` at `at` and waits until the client sees it there.
async fn set(instance: &Instance, ann: &mut Player, block: &str, at: &str) {
    let pos: Vec<i32> = at.split(' ').map(|n| n.parse().unwrap()).collect();
    let [x, y, z] = <[i32; 3]>::try_from(pos).unwrap();
    scene::block(instance, [x, y, z], &format!("{block} strict"));
    let want = state_of(block.split('{').next().unwrap_or(block));
    ann.until(|p| p.client.block_at(x, y, z) == want).await;
}

#[tokio::test]
async fn a_solid_block_holds_chests_shut() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    for chest in [
        "chest",
        "trapped_chest",
        "waxed_oxidized_copper_chest",
        "ender_chest",
    ] {
        set(&instance, &mut ann, chest, "2 63 0").await;
        set(&instance, &mut ann, "stone", ABOVE).await;
        shut(&mut ann).await;
        // Glass is a whole block and conducts nothing.
        set(&instance, &mut ann, "glass", ABOVE).await;
        opens(&mut ann).await;
    }
    // Either half of a large chest holds both shut.
    set(
        &instance,
        &mut ann,
        "chest[facing=north,type=left]",
        "2 63 0",
    )
    .await;
    set(
        &instance,
        &mut ann,
        "chest[facing=north,type=right]",
        "3 63 0",
    )
    .await;
    set(&instance, &mut ann, "stone", "3 64 0").await;
    shut(&mut ann).await;
    set(&instance, &mut ann, "air", "3 64 0").await;
    opens(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sitting_cat_holds_a_chest_shut_and_no_ender_chest() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    set(&instance, &mut ann, "chest", "2 63 0").await;
    scene::summon(
        &instance,
        "cat",
        [2.5, 63.875, 0.5],
        "{Owner:[I;1,2,3,4],Sitting:1b}",
    );
    let cat = entity_kind("cat");
    ann.until(|p| p.client.entity_of_kind(cat).is_some()).await;
    shut(&mut ann).await;
    set(&instance, &mut ann, "ender_chest", "2 63 0").await;
    opens(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_shulker_box_needs_room_for_its_lid() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    set(&instance, &mut ann, "shulker_box", "2 63 0").await;
    set(&instance, &mut ann, "stone", ABOVE).await;
    shut(&mut ann).await;
    // The lid rises half a block, so what starts above that is no hindrance.
    set(&instance, &mut ann, "stone_slab[type=top]", ABOVE).await;
    opens(&mut ann).await;
    set(&instance, &mut ann, "stone_slab[type=bottom]", ABOVE).await;
    shut(&mut ann).await;
    set(&instance, &mut ann, "air", ABOVE).await;
    set(&instance, &mut ann, "shulker_box[facing=east]", "2 63 0").await;
    set(&instance, &mut ann, "stone", "3 63 0").await;
    shut(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_comparator_reads_nothing_from_a_chest_under_a_solid_block() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    let full = r#"chest{Items:[{Slot:0b,id:"minecraft:stone",count:64}]}"#;
    // The chest comes last, so that the comparator beside it hears of it.
    for (z, above) in [(0, "stone"), (2, "glass")] {
        set(&instance, &mut ann, above, &format!("2 64 {z}")).await;
        scene::block(&instance, [3, 63, z], "comparator[facing=west]");
        set(&instance, &mut ann, full, &format!("2 63 {z}")).await;
    }
    let comparator = |powered| state_of(&format!("comparator[facing=west,powered={powered}]"));
    let (off, on) = (comparator(false), comparator(true));
    ann.until(|p| p.client.block_at(3, 63, 2) == on).await;
    ann.stays(600, |p| {
        p.client.block_at(3, 63, 0) == off && p.client.block_at(3, 63, 2) == on
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_comparator_reads_nothing_from_a_chest_under_a_sitting_cat() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = survivor(&instance, "Ann").await;
    let full = r#"chest{Items:[{Slot:0b,id:"minecraft:stone",count:64}]}"#;
    set(&instance, &mut ann, "chest", "2 63 0").await;
    scene::summon(
        &instance,
        "cat",
        [2.5, 63.875, 0.5],
        "{Owner:[I;1,2,3,4],Sitting:1b}",
    );
    set(&instance, &mut ann, "glass", "2 64 2").await;
    // The chest without a cat comes last: once its comparator is on, the other had its turn.
    for z in [0, 2] {
        scene::block(&instance, [3, 63, z], "comparator[facing=west]");
        set(&instance, &mut ann, full, &format!("2 63 {z}")).await;
    }
    passes(
        &mut ann.client,
        [3, 63, 2],
        "comparator[facing=west,powered=true]",
    )
    .await;
    let off = state_of("comparator[facing=west,powered=false]");
    assert_blocks(&ann.client, &[([3, 63, 0], off)]);
    instance.shutdown().await;
}
