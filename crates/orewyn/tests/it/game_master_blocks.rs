//! Command, structure and jigsaw blocks are placed and broken only by a creative player of
//! operator level 2 or more, as vanilla's game master blocks.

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

#[tokio::test]
async fn only_an_operator_cycles_the_level_of_a_light_block() {
    let lists = Lists::new("light-level");
    let extra = lists.toml() + &world("creative", 0.5, None);
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let at = above(1);
    instance.command("setblock 1 63 2 light");
    seen(&mut ann, 600).await;
    seen(&mut bob, 200).await;
    let level = |n: u8| common::building::state_of(&format!("light[level={n}]"));

    // Bob holds a light block, as who aims at one must, and changes and places nothing.
    place(&mut bob, "light", at, 1).await;
    seen(&mut bob, 600).await;
    seen(&mut ann, 200).await;
    assert_eq!(ann.block_at(at[0], at[1], at[2]), level(15));
    assert_eq!(
        bob.block_at(at[0], at[1] + 1, at[2]),
        common::building::state("air")
    );

    // Ann's click turns 15 to 0, and the next one gives 1.
    for (sequence, want) in [(1, 0), (2, 1)] {
        place(&mut ann, "light", at, sequence).await;
        seen(&mut ann, 600).await;
        assert_eq!(ann.block_at(at[0], at[1], at[2]), level(want));
    }
    instance.shutdown().await;
}
