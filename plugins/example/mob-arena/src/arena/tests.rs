//! What a fighter needs from the layout.

use alloc::collections::BTreeSet;
use alloc::vec;

use orewyn::satchel::geom::BlockPos;

use super::{FLOOR_Y, GATES, LOBBY, build};

fn open(arena: &orewyn::satchel::blueprint::Blueprint, x: i32, y: i32, z: i32) -> bool {
    matches!(
        arena.block_at(BlockPos::new(x, y, z)),
        None | Some("minecraft:air")
    )
}

#[test]
fn every_gate_can_be_walked_to_and_nobody_can_walk_out() {
    let arena = build();
    let mut seen = BTreeSet::from([(0, 0)]);
    let mut todo = vec![(0, 0)];
    while let Some((x, z)) = todo.pop() {
        assert!(x * x + z * z <= 21 * 21, "the floor leaks at {x},{z}");
        for (nx, nz) in [(x + 1, z), (x - 1, z), (x, z + 1), (x, z - 1)] {
            let clear = open(&arena, nx, FLOOR_Y + 1, nz) && open(&arena, nx, FLOOR_Y + 2, nz);
            if clear && seen.insert((nx, nz)) {
                todo.push((nx, nz));
            }
        }
    }
    for [x, y, z] in GATES {
        assert_eq!(y, FLOOR_Y + 1);
        assert!(seen.contains(&(x, z)), "gate at {x},{z}");
        assert!(!open(&arena, x, FLOOR_Y, z), "no floor at {x},{z}");
    }
}

#[test]
fn the_balcony_holds_a_player() {
    let arena = build();
    let [x, y, z] = LOBBY;
    assert!(!open(&arena, x, y - 1, z));
    assert!(open(&arena, x, y, z) && open(&arena, x, y + 1, z));
}
