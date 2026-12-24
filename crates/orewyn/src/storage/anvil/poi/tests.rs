//! The POI file form.
#![allow(clippy::unwrap_used, reason = "tests")]

use std::collections::BTreeMap;

use crate::protocol::{Nbt, NbtCompound};
use orewyn_shared::world::BlockPos;
use orewyn_shared::world::poi::{Occupancy, Point};

use super::{POI_TYPES, PoiChunk, PoiRecord, poi_type};
use crate::storage::anvil::world::WorldFolder;

mod files;

const fn at(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos { x, y, z }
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
fn occupancy_reads_the_tickets() {
    let meeting = |free_tickets| Point {
        pos: [0, 0, 0],
        kind: poi_type("meeting").unwrap(),
        free_tickets,
    };
    let which = |free| {
        [Occupancy::HasSpace, Occupancy::IsOccupied, Occupancy::Any]
            .map(|o| o.accepts(&meeting(free)))
    };
    assert_eq!(which(32), [true, false, true]);
    assert_eq!(which(31), [true, true, true]);
    assert_eq!(which(0), [false, true, true]);
}

#[test]
fn the_points_of_a_chunk_follow_its_blocks_and_keep_their_claims() {
    let record = |x, kind: &str, free_tickets| PoiRecord {
        pos: at(x, 0, 0),
        kind: kind.to_owned(),
        free_tickets,
    };
    let point = |x, kind, free_tickets| Point {
        pos: [x, 0, 0],
        kind: poi_type(kind).unwrap(),
        free_tickets,
    };
    let mut chunk = PoiChunk::default();
    let section = chunk.sections.entry(0).or_default();
    section.insert(record(0, "minecraft:home", 0));
    section.insert(record(1, "minecraft:lodestone", 0));
    section.insert(record(2, "mod:shrine", 3));
    let now = [point(0, "home", 0), point(3, "meeting", 32)];
    assert!(chunk.set_points(&now));
    let got: Vec<PoiRecord> = chunk.sections[&0].records().cloned().collect();
    // The tickets are the point's, and a type that orewyn does not know stays.
    let want = [
        record(0, "minecraft:home", 0),
        record(2, "mod:shrine", 3),
        record(3, "minecraft:meeting", 32),
    ];
    assert_eq!(got, want);
    assert!(!chunk.set_points(&now));
    assert_eq!(chunk.claims(), BTreeMap::from([(at(0, 0, 0), 1)]));
    // A claim that was given back is free again in the file.
    assert!(chunk.set_points(&[point(0, "home", 1), now[1]]));
    assert_eq!(chunk.claims(), BTreeMap::new());
}
