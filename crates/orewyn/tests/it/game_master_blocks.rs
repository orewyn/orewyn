//! Command, structure and jigsaw blocks are placed and broken only by a creative player of
//! operator level 2 or more, as vanilla's game master blocks.

use crate::common;
use crate::common::clock;

use common::building::{joined, passes, place, seen_until_ack, start, world};
use common::lists::Lists;
use common::movement::PATIENCE;
use common::scene;
use common::worlds::{seen, stays};
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};

/// Where the block of a placement on `[x, 62, 2]` goes.
fn above(x: i32) -> [i32; 3] {
    [x, 63, 2]
}

fn is_air(client: &TestClient, [x, y, z]: [i32; 3]) -> bool {
    client.block_at(x, y, z) == common::building::state("air")
}

async fn dig(client: &mut TestClient, at: [i32; 3], sequence: i32) {
    client
        .dig(
            PlayerActionKind::StartDestroyBlock,
            at,
            BlockFace::Up,
            sequence,
        )
        .await
        .unwrap();
}

/// Waits until the client sees air at `at` if `air`, or something else if not.
async fn turns(client: &mut TestClient, at: [i32; 3], air: bool) {
    let deadline = clock::now() + PATIENCE;
    while is_air(client, at) != air && clock::now() < deadline {
        seen(client, 100).await;
    }
    assert_eq!(is_air(client, at), air, "{at:?}");
}

#[tokio::test]
async fn only_an_operator_places_and_breaks_game_master_blocks() {
    // Ann is an operator of level 4, Bob is not one.
    let lists = Lists::new("game-master");
    let extra = lists.toml() + &world("creative", 0.5, None);
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;

    for (x, name) in [(1, "command_block"), (2, "structure_block"), (3, "jigsaw")] {
        place(&mut bob, name, [x, 62, 2], x).await;
        seen_until_ack(&mut bob, x).await;
        stays(&mut bob, 300, |c| is_air(c, above(x))).await;

        place(&mut ann, name, [x, 62, 2], x).await;
        turns(&mut ann, above(x), false).await;

        turns(&mut bob, above(x), false).await;
        dig(&mut bob, above(x), 10 + x).await;
        seen_until_ack(&mut bob, 10 + x).await;
        // Bob broke nothing, and lost sight of nothing.
        stays(&mut ann, 300, |c| !is_air(c, above(x))).await;
        stays(&mut bob, 300, |c| !is_air(c, above(x))).await;

        dig(&mut ann, above(x), 10 + x).await;
        turns(&mut ann, above(x), true).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn only_an_operator_cycles_the_level_of_a_light_block() {
    let lists = Lists::new("light-level");
    let extra = lists.toml() + &world("creative", 0.5, None);
    let instance = scene::start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let at = above(1);
    scene::block(&instance, at, "light");
    passes(&mut ann, at, "light[level=15]").await;
    passes(&mut bob, at, "light[level=15]").await;

    // Bob holds a light block, as who aims at one must, and changes and places nothing.
    place(&mut bob, "light", at, 1).await;
    seen_until_ack(&mut bob, 1).await;
    let light = common::building::state_of("light[level=15]");
    let air = common::building::state_of("air");
    stays(&mut bob, 600, |c| {
        c.block_at(at[0], at[1], at[2]) == light && c.block_at(at[0], at[1] + 1, at[2]) == air
    })
    .await;

    // Ann's click turns 15 to 0, and the next one gives 1.
    place(&mut ann, "light", at, 1).await;
    passes(&mut ann, at, "light[level=0]").await;
    place(&mut ann, "light", at, 2).await;
    passes(&mut ann, at, "light[level=1]").await;
    instance.shutdown().await;
}
