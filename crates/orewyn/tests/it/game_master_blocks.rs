//! Command, structure and jigsaw blocks are placed and broken only by a creative player of
//! operator level 2 or more, as vanilla's game master blocks.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{joined, place, start, world};
use common::lists::Lists;
use common::worlds::seen;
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
    seen(client, 600).await;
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
        seen(&mut bob, 600).await;
        assert!(is_air(&bob, above(x)), "Bob placed a {name}");

        place(&mut ann, name, [x, 62, 2], x).await;
        seen(&mut ann, 600).await;
        assert!(!is_air(&ann, above(x)), "Ann could not place a {name}");

        seen(&mut bob, 200).await;
        dig(&mut bob, above(x), 10 + x).await;
        seen(&mut ann, 200).await;
        assert!(!is_air(&ann, above(x)), "Bob broke a {name}");
        assert!(!is_air(&bob, above(x)), "Bob lost the {name}");

        dig(&mut ann, above(x), 10 + x).await;
        assert!(is_air(&ann, above(x)), "Ann could not break a {name}");
    }
    instance.shutdown().await;
}
