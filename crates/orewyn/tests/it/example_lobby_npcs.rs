//! The staff of the example lobby: player NPCs on the island.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::lobby::{arrive, start};
use orewyn_testclient::Other;

#[tokio::test]
async fn the_staff_stand_on_the_island() {
    let (_dir, instance) = start().await;
    let (mut ann, _) = arrive(&instance, "Ann").await;
    // The staff come once the lobby has seen its island; `arrive` may have read past them.
    let (mut bob, _) = common::worlds::join(&instance, "Bob").await;
    let seen = bob.others_for(Duration::from_secs(3)).await.unwrap();
    let names: Vec<&str> = seen
        .iter()
        .filter_map(|o| match o {
            Other::Listed {
                name: Some(n),
                listed: Some(false),
                ..
            } => Some(n.as_str()),
            _ => None,
        })
        .collect();
    let mut sorted = names.clone();
    sorted.sort_unstable();
    assert_eq!(sorted, ["Clockkeeper", "Dockmaster", "Porter"], "{seen:?}");
    let registry = common::flat::registry();
    let air = registry.state_id("minecraft:air", &[]);
    // Each stands on a floor with room for its body.
    for [x, z] in [[5, -5], [2, -13], [-29, 5]] {
        for y in [101, 102] {
            assert_eq!(ann.block_at(x, y, z), air, "inside a block at {x} {y} {z}");
        }
        assert_ne!(ann.block_at(x, 100, z), air, "no floor at {x} {z}");
    }
    common::worlds::seen(&mut ann, 100).await;
    instance.shutdown().await;
}
