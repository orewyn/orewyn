//! The items with which a creative player breaks no block (issue #3503).

use crate::common;

use common::building::{dig, seen_until_ack, state_of};
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;

use super::{AT, with};

/// A block of the floor under [`AT`].
const FLOOR: [i32; 3] = [AT[0], AT[1] - 1, AT[2]];

#[tokio::test]
async fn a_creative_player_breaks_no_block_with_a_sword_or_a_mace() {
    let stone = state_of("stone");
    for (held, want) in [
        ("diamond_sword", stone),
        ("mace", stone),
        ("diamond_pickaxe", Some(0)),
    ] {
        let (instance, mut ann) = with("creative", Some(held)).await;
        dig(&mut ann, PlayerActionKind::StartDestroyBlock, FLOOR, 1).await;
        seen_until_ack(&mut ann, 1).await;
        assert_eq!(ann.block_at(FLOOR[0], FLOOR[1], FLOOR[2]), want, "{held}");
        instance.shutdown().await;
    }
}
