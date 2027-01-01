//! The collision work that one player's moves cause in a tick has a budget, whatever the
//! number of move packets.

use crate::common::scene;
use orewyn::tools::testclient::protocol::generated::play::serverbound::MovePlayerPos;
use orewyn::tools::testclient::protocol::generated::types::MoveFlags;

use crate::common;
use common::building::{joined, world};
use common::movement::{setbacks, teleport, walk_until};
use common::worlds::{nothing_for, round_trip};

#[tokio::test]
async fn a_burst_of_far_moves_is_held() {
    let physics = "physics = \"vanilla:physics\"\n";
    let config = world("creative", 0.5, None) + physics;
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // Without the rule no distance is too far, so only the budget can refuse.
    scene::gamerule(&instance, "player_movement_check", false);

    // Small moves stay within the budget.
    for x in [1.5, 2.5] {
        ann.move_to(x, 64.0, 0.5).await.unwrap();
    }
    let got = round_trip(&mut ann, "Ann").await;
    assert_eq!(setbacks(&mut ann, &got).await, [], "{got:?}");
    nothing_for(&mut ann, 500, teleport).await;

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
