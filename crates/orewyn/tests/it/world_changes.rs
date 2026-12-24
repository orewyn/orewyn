//! What the world changes by itself raises events: a plugin keeps coral from dying, leaves from
//! decaying, lava and concrete powder from setting and pistons from moving.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{assert_blocks, joined, providers, state_of, world};
use common::clients::only;
use common::logs;
use common::plugins;
use common::worlds::seen;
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
    let dir = only("test:hands", "");
    let text = format!(
        "{}[tick]\nrandom-tick-speed = 1000\n",
        world("creative", 0.5, None)
    );
    let config = plugins::config(&dir, &text);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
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
    seen(&mut ann, 3_000).await;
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
