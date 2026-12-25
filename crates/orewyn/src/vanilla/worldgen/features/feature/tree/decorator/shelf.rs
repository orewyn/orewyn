//! The shelf mushroom decorator.

use super::Context;
use crate::vanilla::worldgen::features::pos::{Pos, below};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::random::RandomSource;

fn replaceable(c: &Context, pos: Pos) -> bool {
    c.is_replaceable(pos) && !c.water_nearby(pos)
}

fn has_mushroom(c: &Context, pos: Pos) -> bool {
    c.p.is_block(pos, "minecraft:shelf_mushroom")
}

fn adjacent_mushroom(c: &Context, pos: Pos) -> bool {
    Dir::HORIZONTAL.iter().any(|d| has_mushroom(c, d.from(pos)))
}

fn put(c: &mut Context, pos: Pos, facing: Dir) {
    let age = c.p.random.next_int_bounded(2).to_string();
    let s = c.block(
        "minecraft:shelf_mushroom",
        &[("age", &age), ("facing", facing.name())],
    );
    c.set(pos, s);
}

// complexity: 38, from before the limit (#1446)
pub(super) fn place(c: &mut Context, prob: f32) {
    if c.p.random.next_float() >= prob || c.logs.is_empty() {
        return;
    }
    let first = c.logs[0];
    let last = c.logs[c.logs.len() - 1];
    if first[1] == last[1] {
        let dirs = if first[0] == last[0] {
            [Dir::East, Dir::West]
        } else {
            [Dir::North, Dir::South]
        };
        for log in c.logs.clone() {
            for facing in dirs {
                if c.p.random.next_float() > 0.25 {
                    continue;
                }
                let at = facing.from(log);
                if replaceable(c, at) && !adjacent_mushroom(c, at) && !adjacent_mushroom(c, log) {
                    put(c, at, facing);
                }
            }
        }
    } else {
        let a = Dir::random_horizontal(c.p.random);
        let dirs = [a, a.clockwise()];
        for log in c.logs.clone() {
            let dy = log[1] - first[1];
            if !(1..=4).contains(&dy) {
                continue;
            }
            for facing in dirs {
                if c.p.random.next_float() > 0.25 {
                    continue;
                }
                let at = facing.from(log);
                if replaceable(c, at) && !has_mushroom(c, below(at)) {
                    put(c, at, facing);
                    break;
                }
            }
        }
    }
}
