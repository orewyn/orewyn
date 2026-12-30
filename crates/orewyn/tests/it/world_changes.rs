//! What the world changes by itself raises events: a plugin keeps coral from dying, leaves from
//! decaying, lava and concrete powder from setting and pistons from moving. Powder that falls
//! or is pushed into water sets no more than powder that water reaches.

use crate::common;
use crate::common::clock::count_ticks;

use common::building::{assert_blocks, joined, providers, state_of, world};
use common::clients::only;
use common::logs;
use common::plugins;
use common::worlds::{seen, seen_for_ticks};
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

/// What stands east of x = 0 changes, and the same west of it does not: `test:hands` cancels
/// every change there. Each row is the z of the pair, what is set at z + 1 to set the change
/// off, and the block before and after. Water flows seven blocks, so its rows stand apart.
const PAIRS: [(i32, &str, &str, &str); 5] = [
    (3, "air", "brain_coral_block", "dead_brain_coral_block"),
    (6, "air", "oak_leaves[distance=7,persistent=false]", "air"),
    (18, "water", "lava", "obsidian"),
    (28, "water", "white_concrete_powder", "white_concrete"),
    (
        -6,
        "redstone_block",
        "piston[facing=up]",
        "piston[extended=true,facing=up]",
    ),
];

/// Waits until the client sees `want` at `at`, for at most 60 seconds.
async fn becomes(client: &mut TestClient, [x, y, z]: [i32; 3], want: &str) {
    for _ in 0..600 {
        if client.block_at(x, y, z) == state_of(want) {
            return;
        }
        seen(client, 100).await;
    }
    assert_blocks(client, &[([x, y, z], state_of(want))]);
}

#[tokio::test]
async fn a_plugin_keeps_blocks_as_they_are() {
    logs::capture();
    let dir = only("test:hands");
    let text = format!(
        "{}[tick]\nrandom-tick-speed = 1000\n",
        world("creative", 0.5, None)
    );
    let config = plugins::config(&dir, &text);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;
    for (z, beside, before, _) in PAIRS {
        for x in [-4, 4] {
            instance.command(&format!("setblock {x} 63 {z} {before}"));
            instance.command(&format!("setblock {x} 63 {} {beside}", z + 1));
        }
    }
    // This piston stands east of x = 0, and would push the stone west of it.
    for (x, block) in [
        (0, "stone"),
        (1, "piston[facing=west]"),
        (2, "redstone_block"),
    ] {
        instance.command(&format!("setblock {x} 63 -10 {block}"));
    }
    // And a sticky piston that would pull a stone from west of it.
    for (x, block) in [
        (-1, "stone"),
        (0, "piston_head[facing=west,type=sticky]"),
        (1, "sticky_piston[extended=true,facing=west]"),
    ] {
        instance.command(&format!("setblock {x} 63 -13 {block}"));
    }
    for (z, _, _, after) in PAIRS {
        becomes(&mut ann, [4, 63, z], after).await;
    }
    seen_for_ticks(&instance, &mut ann, 60).await;
    for (z, _, before, _) in PAIRS {
        assert_blocks(&ann, &[([-4, 63, z], state_of(before))]);
    }
    assert_blocks(
        &ann,
        &[
            ([1, 63, -10], state_of("piston[facing=west]")),
            ([0, 63, -10], state_of("stone")),
            ([-1, 63, -13], state_of("stone")),
        ],
    );
    instance.shutdown().await;
}

/// Powder that falls into the water at x, and powder that a piston moves beside water: the
/// piston at x + 1 carries a slime block with the powder stuck to its west side, so that
/// the piston's own event lies east of x = 0 also when the powder lies west of it.
#[tokio::test]
async fn a_plugin_keeps_concrete_powder_that_falls_or_is_moved_into_water() {
    logs::capture();
    let dir = only("test:hands");
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;
    let set = |x: i32, y: i32, z: i32, block: &str| {
        instance.command(&format!("setblock {x} {y} {z} {block}"));
    };
    for x in [-4, 4] {
        set(x, 62, 12, "water");
        set(x, 66, 12, "white_concrete_powder");
    }
    for x in [-1, 3] {
        for (dx, dz) in [(-2, -2), (-1, -3), (-1, -1)] {
            set(x + dx, 63, 20 + dz, "stone");
        }
        set(x + 1, 62, 19, "white_glazed_terracotta");
        set(x + 1, 62, 18, "white_glazed_terracotta");
        set(x, 63, 19, "white_concrete_powder");
        set(x + 1, 63, 19, "slime_block");
        set(x + 1, 63, 20, "piston[facing=north]");
        set(x - 1, 63, 18, "water");
        set(x + 1, 63, 21, "redstone_block");
    }
    becomes(&mut ann, [4, 62, 12], "white_concrete").await;
    becomes(&mut ann, [3, 63, 18], "white_concrete").await;
    becomes(&mut ann, [-4, 62, 12], "white_concrete_powder").await;
    becomes(&mut ann, [-1, 63, 18], "white_concrete_powder").await;
    seen_for_ticks(&instance, &mut ann, 60).await;
    assert_blocks(
        &ann,
        &[
            ([-4, 62, 12], state_of("white_concrete_powder")),
            ([-1, 63, 18], state_of("white_concrete_powder")),
        ],
    );
    instance.shutdown().await;
}
