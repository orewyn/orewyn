//! Vines, cocoa pods and the beehive.

use orewyn_shared::world::{Compound, Tag};

use super::Context;
use crate::vanilla::worldgen::features::pos::{Pos, rel};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::random::shuffle;

/// `placeVine(pos, property)`.
fn vine(c: &mut Context, pos: Pos, face: &str) {
    let s = c.block("minecraft:vine", &[(face, "true")]);
    c.set(pos, s);
}

/// The side of a vine that touches the log at `dir` from the vine's block.
fn face(dir: Dir) -> &'static str {
    dir.opposite().name()
}

pub(super) fn trunk_vine(c: &mut Context) {
    for log in c.logs.clone() {
        for dir in [Dir::West, Dir::East, Dir::North, Dir::South] {
            if c.p.random.next_int_bounded(3) > 0 {
                let at = dir.from(log);
                if c.is_air(at) {
                    vine(c, at, face(dir));
                }
            }
        }
    }
}

fn hanging(c: &mut Context, pos: Pos, face: &str) {
    vine(c, pos, face);
    let mut below = [pos[0], pos[1] - 1, pos[2]];
    let mut left = 4;
    while c.is_air(below) && left > 0 {
        vine(c, below, face);
        below[1] -= 1;
        left -= 1;
    }
}

pub(super) fn leave_vine(c: &mut Context, prob: f32) {
    for leaf in c.leaves.clone() {
        for dir in [Dir::West, Dir::East, Dir::North, Dir::South] {
            if c.p.random.next_float() < prob {
                let at = dir.from(leaf);
                if c.is_air(at) {
                    hanging(c, at, face(dir));
                }
            }
        }
    }
}

pub(super) fn cocoa(c: &mut Context, prob: f32) {
    if c.p.random.next_float() >= prob || c.logs.is_empty() {
        return;
    }
    let tree_y = c.logs[0][1];
    for log in c.logs.clone() {
        if log[1] - tree_y > 2 {
            continue;
        }
        for dir in Dir::HORIZONTAL {
            if c.p.random.next_float() <= 0.25 {
                let at = dir.opposite().from(log);
                if c.is_air(at) {
                    let age = c.p.random.next_int_bounded(3).to_string();
                    let s = c.block("minecraft:cocoa", &[("age", &age), ("facing", dir.name())]);
                    c.set(at, s);
                }
            }
        }
    }
}

/// `BeehiveBlockEntity.Occupant.create`: a bee that has been in the nest for `ticks`.
fn bee(ticks: i32) -> Tag {
    let entity = Compound::from([("id".into(), Tag::String("minecraft:bee".into()))]);
    Tag::Compound(Compound::from([
        ("entity_data".into(), Tag::Compound(entity)),
        ("ticks_in_hive".into(), Tag::Int(ticks)),
        ("min_ticks_in_hive".into(), Tag::Int(600)),
    ]))
}

pub(super) fn beehive(c: &mut Context, prob: f32) {
    if c.logs.is_empty() || c.p.random.next_float() >= prob {
        return;
    }
    let first_log = c.logs[0][1];
    let last_log = c.logs[c.logs.len() - 1][1];
    let hive_y = if c.leaves.is_empty() {
        (first_log + 1 + c.p.random.next_int_bounded(3)).min(last_log)
    } else {
        (c.leaves[0][1] - 1).max(first_log + 1)
    };
    let mut places: Vec<Pos> = Vec::new();
    for log in c.logs.iter().filter(|l| l[1] == hive_y) {
        for dir in [Dir::East, Dir::South, Dir::West] {
            places.push(rel(*log, dir, 1));
        }
    }
    if places.is_empty() {
        return;
    }
    shuffle(&mut places, c.p.random);
    let found = places
        .iter()
        .find(|p| c.is_air(**p) && c.is_air(Dir::South.from(**p)))
        .copied();
    if let Some(pos) = found {
        let s = c.block("minecraft:bee_nest", &[("facing", "south")]);
        c.set(pos, s);
        // The bee nest's block entity exists during generation: it draws the bees' ticks.
        let count = 2 + c.p.random.next_int_bounded(2);
        let bees = (0..count)
            .map(|_| bee(c.p.random.next_int_bounded(599)))
            .collect();
        if let Some(nest) = c.p.region.block_entity_mut(pos[0], pos[1], pos[2]) {
            nest.insert("bees".into(), Tag::List(bees));
        }
    }
}
