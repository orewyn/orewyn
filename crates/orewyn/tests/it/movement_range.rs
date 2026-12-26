//! A position outside the range of the world is refused, also in a world that
//! checks no moves because it has no physics provider
//! ([ADR-0534](../../../docs/adr/ADR-0534-refuse-a-position-outside-the-world.md)).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;
use common::building::{joined, start, world};
use common::movement::{teleport, walk, walk_until};
use orewyn::tools::testclient::Seen;

#[tokio::test]
async fn a_position_outside_the_world_does_not_move_the_player() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    walk(&mut ann, &[[1.5, 64.0, 0.5], [1.5, 1e300, 0.5]]).await;

    // Teleports the player to where the instance has it.
    instance.command("execute as Ann at @s run tp @s ~ ~ ~");
    let got = walk_until(&mut ann, &[], teleport).await;
    let at: Vec<_> = got
        .iter()
        .filter_map(|s| match s {
            Seen::Teleport { position, .. } => Some(*position),
            _ => None,
        })
        .collect();
    assert_eq!(at, [(1.5, 64.0, 0.5)], "{got:?}");
    instance.shutdown().await;
}
