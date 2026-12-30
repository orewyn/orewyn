//! Fire reaches a client (milestone 0.2.3): flint and steel lights it, it burns wool away, and
//! a plugin keeps it from spreading.

use crate::common;
use crate::common::clock::count_ticks;

use common::building::{
    HOTBAR, assert_blocks, item, joined, passes, place, plain, providers, state, world,
};
use common::clients::only;
use common::logs;
use common::plugins;
use common::worlds::{seen, stays};
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

/// Where the wool stands, on both sides of the netherrack that burns.
const EAST: [i32; 3] = [1, 64, 3];
const WEST: [i32; 3] = [-1, 64, 3];

/// Builds netherrack between two blocks of wool and lights it.
async fn light(client: &mut TestClient) {
    place(client, "netherrack", [0, 62, 3], 1).await;
    for (sequence, x) in [(2, -1), (4, 1)] {
        place(client, "stone", [x, 62, 3], sequence).await;
        passes(client, [x, 63, 3], "stone").await;
        place(client, "white_wool", [x, 63, 3], sequence + 1).await;
        passes(client, [x, 64, 3], "white_wool").await;
    }
    assert_blocks(
        client,
        &[(EAST, state("white_wool")), (WEST, state("white_wool"))],
    );
    client
        .set_creative_slot(HOTBAR, item("flint_and_steel"))
        .await
        .unwrap();
    client
        .use_item_on([0, 63, 3], BlockFace::Up, 6)
        .await
        .unwrap();
}

/// Waits until the wool at `at` has burnt: a tick of fire comes about every two seconds.
async fn burns(client: &mut TestClient, at: [i32; 3]) {
    let [x, y, z] = at;
    for _ in 0..1200 {
        if client.block_at(x, y, z) != state("white_wool") {
            return;
        }
        seen(client, 100).await;
    }
    panic!("the wool at {at:?} did not burn");
}

#[tokio::test]
async fn flint_and_steel_lights_a_fire_that_burns_wool() {
    logs::capture();
    let config = plain(&world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;
    light(&mut ann).await;
    burns(&mut ann, EAST).await;
    burns(&mut ann, WEST).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_stops_the_spread() {
    logs::capture();
    // `test:hands` cancels spreading to x < 0.
    let dir = only("test:hands");
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;
    light(&mut ann).await;
    burns(&mut ann, EAST).await;
    // The fire on the netherrack never dies, so the wool gets many more chances.
    let [x, y, z] = WEST;
    let kept = |c: &TestClient| c.block_at(x, y, z) == state("white_wool");
    stays(&mut ann, 15_000, kept).await;
    instance.shutdown().await;
}
