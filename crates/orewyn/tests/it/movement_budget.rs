//! The collision work that one player's moves cause in a tick has a budget, whatever the
//! number of move packets.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::tools::testclient::protocol::generated::play::serverbound::MovePlayerPos;
use orewyn::tools::testclient::protocol::generated::types::MoveFlags;

use crate::common;
use common::building::{joined, start, world};
use common::movement::{setbacks, teleport, walk, walk_until};

#[tokio::test]
async fn a_burst_of_far_moves_is_held() {
    let physics = "physics = \"vanilla:physics\"\n";
    let config = world("creative", 0.5, None) + physics;
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // Without the rule no distance is too far, so only the budget can refuse.
    instance.command("gamerule player_movement_check false");

    // Small moves stay within the budget.
    let near = [[1.5, 64.0, 0.5], [2.5, 64.0, 0.5]];
    let got = walk(&mut ann, &near).await;
    assert_eq!(setbacks(&mut ann, &got).await, [], "{got:?}");

    let flags = MoveFlags {
        on_ground: false,
        horizontal_collision: false,
    };
    let [near_end, far_end] = [[2.5, 64.0, 0.5], [14.5, 76.0, 12.5]];
    let burst: Vec<_> = (0..100)
        .map(|i| {
            let [x, y, z] = if i % 2 == 0 { far_end } else { near_end };
            MovePlayerPos {
                x,
                y,
                z,
                flags: flags.clone(),
            }
        })
        .collect();
    ann.send_together(&burst).await.unwrap();
    let got = walk_until(&mut ann, &[], teleport).await;
    assert!(!setbacks(&mut ann, &got).await.is_empty(), "{got:?}");
    instance.shutdown().await;
}
