//! A player builds a circuit and a client sees it work, with `vanilla:redstone` on and off.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{assert_blocks, joined, place, start, state_of, world};
use common::worlds::seen;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

const LEVER: [i32; 3] = [1, 63, 2];
const DUST: [i32; 3] = [2, 63, 2];
const REPEATER: [i32; 3] = [3, 63, 2];
const LAMP: [i32; 3] = [4, 63, 2];

/// A lever, dust, a repeater and a lamp in a row from west to east, placed by hand.
async fn build(client: &mut TestClient) {
    for (sequence, (item, [x, y, z])) in (1..).zip([
        ("lever", LEVER),
        ("redstone", DUST),
        ("redstone_lamp", LAMP),
    ]) {
        place(client, item, [x, y - 1, z], sequence).await;
    }
    seen(client, 500).await;
}

async fn click(client: &mut TestClient, at: [i32; 3], sequence: i32) {
    client
        .use_item_on(at, BlockFace::Up, sequence)
        .await
        .unwrap();
}

/// Waits until the client sees `want` at `at`, for at most five seconds.
async fn becomes(client: &mut TestClient, at: [i32; 3], want: &str) {
    let want = state_of(want);
    let [x, y, z] = at;
    for _ in 0..50 {
        if client.block_at(x, y, z) == want {
            break;
        }
        seen(client, 100).await;
    }
    assert_blocks(client, &[(at, want)]);
}

#[tokio::test]
async fn a_lever_powers_dust_a_repeater_and_a_lamp() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    build(&mut ann).await;
    // The repeater's output is its east side: it faces the west, where its input is.
    instance.command("setblock 3 63 2 repeater[facing=west]");
    becomes(&mut ann, DUST, "redstone_wire[east=side,west=side]").await;

    click(&mut ann, LEVER, 10).await;
    becomes(
        &mut ann,
        DUST,
        "redstone_wire[east=side,west=side,power=15]",
    )
    .await;
    becomes(&mut ann, REPEATER, "repeater[facing=west,powered=true]").await;
    becomes(&mut ann, LAMP, "redstone_lamp[lit=true]").await;

    // A click on the repeater sets the next delay.
    click(&mut ann, REPEATER, 11).await;
    becomes(
        &mut ann,
        REPEATER,
        "repeater[facing=west,delay=2,powered=true]",
    )
    .await;

    click(&mut ann, LEVER, 12).await;
    becomes(&mut ann, LAMP, "redstone_lamp").await;
    becomes(&mut ann, DUST, "redstone_wire[east=side,west=side]").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn without_the_plugin_redstone_does_nothing() {
    let config = format!(
        "{}[plugins]\n\"vanilla:redstone\" = false\n",
        world("creative", 0.5, None)
    );
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 4 63 2 redstone_lamp");
    instance.command("setblock 3 63 2 redstone_block");
    becomes(&mut ann, [3, 63, 2], "redstone_block").await;
    seen(&mut ann, 500).await;
    assert_blocks(&ann, &[(LAMP, state_of("redstone_lamp"))]);
    instance.shutdown().await;
}
