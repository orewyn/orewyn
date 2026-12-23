//! The mountain behind the lobby: a player can walk from the plaza up to its summit.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::collections::{BTreeSet, VecDeque};

use crate::common;

use common::lobby::start_far;
use orewyn_testclient::TestClient;
use orewyn_world::BlockRegistry;

/// What a player walks through.
const OPEN: [&str; 8] = [
    "minecraft:air",
    "minecraft:short_grass",
    "minecraft:fern",
    "minecraft:poppy",
    "minecraft:oxeye_daisy",
    "minecraft:cornflower",
    "minecraft:snow",
    "minecraft:hanging_roots",
];

/// The height of the lookout on the summit, for the feet of a player on it.
const SUMMIT: i32 = 169;

type Spot = (i32, i32, i32);

/// Whether a player can stand with their feet at `spot`.
fn stands(client: &TestClient, registry: &BlockRegistry, (x, y, z): Spot) -> bool {
    let name = |y| {
        let state = client.block_at(x, y, z)?;
        registry.block_name(state)
    };
    let open = |y| name(y).is_some_and(|n| OPEN.contains(&n));
    // A fence or a wall is too high to step on, and water is no floor.
    let floor = name(y - 1).is_some_and(|n| {
        !OPEN.contains(&n)
            && !n.ends_with("_fence")
            && !n.ends_with("_wall")
            && !n.ends_with("water")
    });
    floor && open(y) && open(y + 1)
}

/// The highest feet that a player reaches on foot from `from`, climbing one block at a time
/// and dropping at most three.
fn climb(client: &TestClient, registry: &BlockRegistry, from: Spot) -> i32 {
    let mut seen = BTreeSet::from([from]);
    let mut queue = VecDeque::from([from]);
    let mut best = from.1;
    while let Some((x, y, z)) = queue.pop_front() {
        best = best.max(y);
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for dy in -3..=1 {
                let next = (x + dx, y + dy, z + dz);
                if stands(client, registry, next) && seen.insert(next) {
                    queue.push_back(next);
                }
            }
        }
    }
    best
}

#[tokio::test]
async fn the_summit_can_be_walked_to_from_the_plaza() {
    let (_dir, ann, instance) = start_far().await;
    let registry = common::flat::registry();
    let top = climb(&ann, &registry, (0, 101, 4));
    assert!(top >= SUMMIT, "the walk ends at y {top}");
    instance.shutdown().await;
}
