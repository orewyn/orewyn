//! The POI file form, the index and its queries.
#![allow(clippy::unwrap_used, reason = "tests")]

use crate::protocol::{Nbt, NbtCompound};
use orewyn_shared::world::BlockPos;
use orewyn_shared::world::poi::Point;

use super::{Occupancy, POI_TYPES, PoiChunk, PoiIndex, PoiRecord, poi_type};
use crate::storage::anvil::world::WorldFolder;

mod files;

const fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos { x, y, z }
}

fn any(_: &str) -> bool {
    true
}

fn index(points: &[(BlockPos, &str)]) -> PoiIndex {
    let mut index = PoiIndex::new(5141);
    for (pos, kind) in points {
        assert!(index.add(*pos, kind), "{pos:?}");
    }
    index
}

fn positions<'a>(records: impl Iterator<Item = &'a PoiRecord>) -> Vec<(i32, i32, i32)> {
    records.map(|r| (r.pos.x, r.pos.y, r.pos.z)).collect()
}

#[test]
fn the_type_table_is_sorted_and_has_vanillas_tickets() {
    assert!(POI_TYPES.windows(2).all(|w| w[0].name < w[1].name));
    let tickets = |id| poi_type(id).map(|t| (t.max_tickets, t.valid_range));
    assert_eq!(tickets("minecraft:meeting"), Some((32, 6)));
    assert_eq!(tickets("home"), Some((1, 1)));
    assert_eq!(tickets("minecraft:nether_portal"), Some((0, 1)));
    assert_eq!(tickets("mod:home"), None);
}

#[test]
fn adding_and_removing() {
    let mut index = index(&[(at(-1, -1, -1), "home")]);
    let record = index.get(at(-1, -1, -1)).unwrap();
    assert_eq!(
        (record.kind.as_str(), record.free_tickets),
        ("minecraft:home", 1)
    );
    assert!(
        !index.add(at(-1, -1, -1), "minecraft:home"),
        "already there"
    );
    assert!(!index.add(at(0, 0, 0), "minecraft:nothing"));
    assert!(
        index.add(at(-1, -1, -1), "bee_nest"),
        "another type replaces"
    );
    assert_eq!(index.get(at(-1, -1, -1)).unwrap().free_tickets, 0);
    assert!(index.remove(at(-1, -1, -1)));
    assert!(!index.remove(at(-1, -1, -1)));
    assert_eq!(index.get(at(-1, -1, -1)), None);
}

#[test]
fn tickets_are_claimed_and_released_within_the_maximum() {
    let pos = at(3, 64, 3);
    let mut index = index(&[(pos, "home")]);
    assert!(!index.release(pos), "all are free already");
    assert!(index.claim(pos));
    assert!(!index.claim(pos), "none is free");
    assert_eq!(index.get(pos).unwrap().free_tickets, 0);
    assert!(index.release(pos));
    assert_eq!(index.get(pos).unwrap().free_tickets, 1);
    assert!(!index.claim(at(9, 9, 9)));
    assert!(!index.release(at(9, 9, 9)));
}

#[test]
fn square_and_range_use_vanillas_distances() {
    let index = index(&[
        (at(0, 64, 0), "home"),
        (at(16, 64, 0), "home"),
        (at(12, 64, 12), "home"),
        (at(0, 300, 0), "home"),
        (at(17, 64, 0), "home"),
        (at(-16, 64, -16), "home"),
    ]);
    let square = positions(index.in_square(any, at(0, 64, 0), 16, Occupancy::Any));
    let mut square_sorted = square.clone();
    square_sorted.sort_unstable();
    assert_eq!(
        square_sorted,
        [
            (-16, 64, -16),
            (0, 64, 0),
            (0, 300, 0),
            (12, 64, 12),
            (16, 64, 0)
        ]
    );
    // Chunks by z then x, sections from the bottom.
    assert_eq!(square[0], (-16, 64, -16));
    let range = positions(index.in_range(any, at(0, 64, 0), 16, Occupancy::Any));
    assert_eq!(range, [(0, 64, 0), (16, 64, 0)]);
    assert_eq!(
        index
            .in_range(any, at(0, 64, 0), -1, Occupancy::Any)
            .count(),
        0
    );
}

#[test]
fn queries_filter_by_type_and_occupancy() {
    let mut index = index(&[
        (at(0, 0, 0), "home"),
        (at(1, 0, 0), "meeting"),
        (at(2, 0, 0), "beehive"),
    ]);
    assert!(index.claim(at(1, 0, 0)));
    let found = |o| positions(index.in_range(any, at(0, 0, 0), 8, o));
    assert_eq!(found(Occupancy::HasSpace), [(0, 0, 0), (1, 0, 0)]);
    assert_eq!(found(Occupancy::IsOccupied), [(1, 0, 0)]);
    assert_eq!(found(Occupancy::Any).len(), 3);
    let homes = |k: &str| k == "minecraft:home";
    let only = index.in_range(homes, at(0, 0, 0), 8, Occupancy::Any);
    assert_eq!(positions(only), [(0, 0, 0)]);
}

#[test]
fn nearest_and_take() {
    let mut index = index(&[
        (at(10, 0, 0), "home"),
        (at(-4, 0, 0), "home"),
        (at(0, 40, 0), "home"),
    ]);
    let nearest = |keep: fn(BlockPos) -> bool| {
        index
            .nearest(any, keep, at(0, 0, 0), 64, Occupancy::Any)
            .map(|r| r.pos)
    };
    assert_eq!(nearest(|_| true), Some(at(-4, 0, 0)));
    assert_eq!(nearest(|p| p.x >= 0), Some(at(10, 0, 0)));
    let taken = index.take(any, |_| true, at(0, 0, 0), 64);
    assert_eq!(taken, Some(at(-4, 0, 0)), "the first in iteration order");
    assert_eq!(index.get(at(-4, 0, 0)).unwrap().free_tickets, 0);
    let next = index.take(any, |r| r.pos.x != 10, at(0, 0, 0), 64);
    assert_eq!(next, Some(at(0, 40, 0)));
    assert_eq!(index.take(any, |r| r.pos.x != 10, at(0, 0, 0), 64), None);
}

#[test]
fn changed_chunks_are_reported_once() {
    let mut index = index(&[(at(0, 0, 0), "home"), (at(-20, 0, 40), "home")]);
    assert_eq!(index.take_dirty(), [(0, 0), (-2, 2)]);
    assert_eq!(index.take_dirty(), []);
    assert!(!index.release(at(0, 0, 0)));
    assert_eq!(index.take_dirty(), [], "nothing changed");
    assert!(index.claim(at(0, 0, 0)));
    assert_eq!(index.take_dirty(), [(0, 0)]);
    assert_eq!(
        index.unload_chunk(-2, 2).map(|(_, changed)| changed),
        Some(false)
    );
    assert!(index.release(at(0, 0, 0)));
    assert_eq!(
        index.unload_chunk(0, 0).map(|(_, changed)| changed),
        Some(true)
    );
    assert_eq!(index.get(at(0, 0, 0)), None);
}

#[test]
fn the_points_of_a_chunk_follow_its_blocks_and_keep_their_claims() {
    let record = |x, kind: &str, free_tickets| PoiRecord {
        pos: at(x, 0, 0),
        kind: kind.to_owned(),
        free_tickets,
    };
    let point = |x, kind| Point {
        pos: [x, 0, 0],
        kind: poi_type(kind).unwrap(),
    };
    let mut chunk = PoiChunk::default();
    let section = chunk.sections.entry(0).or_default();
    section.insert(record(0, "minecraft:home", 0));
    section.insert(record(1, "minecraft:lodestone", 0));
    section.insert(record(2, "mod:shrine", 3));
    assert!(chunk.set_points(&[point(0, "home"), point(3, "meeting")]));
    let got: Vec<PoiRecord> = chunk.sections[&0].records().cloned().collect();
    // A claimed home stays claimed, and a type that orewyn does not know stays.
    let want = [
        record(0, "minecraft:home", 0),
        record(2, "mod:shrine", 3),
        record(3, "minecraft:meeting", 32),
    ];
    assert_eq!(got, want);
    assert!(!chunk.set_points(&[point(0, "home"), point(3, "meeting")]));
}
