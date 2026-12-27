//! Pale moss and the creaking heart.

use super::Context;
use crate::vanilla::worldgen::features::feature::tree::place_named;
use crate::vanilla::worldgen::features::pos::{Pos, above, below};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::random::shuffle;

fn hanger(c: &mut Context, mut pos: Pos) {
    while c.is_air(below(pos)) && c.p.random.next_float() >= 0.5 {
        let s = c.block("minecraft:pale_hanging_moss", &[("tip", "false")]);
        c.set(pos, s);
        pos = below(pos);
    }
    let s = c.block("minecraft:pale_hanging_moss", &[("tip", "true")]);
    c.set(pos, s);
}

pub(super) fn pale_moss(c: &mut Context, leaves: f32, trunk: f32, ground: f32) {
    let mut shuffled = c.logs.clone();
    shuffle(&mut shuffled, c.p.random);
    if shuffled.is_empty() {
        return;
    }
    let mut origin = shuffled[0];
    for p in &shuffled {
        if p[1] < origin[1] {
            origin = *p;
        }
    }
    if c.p.random.next_float() < ground {
        place_named(c.p, "minecraft:pale_moss_patch", above(origin, 1));
    }
    for log in c.logs.clone() {
        if c.p.random.next_float() < trunk && c.is_air(below(log)) {
            hanger(c, below(log));
        }
    }
    for leaf in c.leaves.clone() {
        if c.p.random.next_float() < leaves && c.is_air(below(leaf)) {
            hanger(c, below(leaf));
        }
    }
}

pub(super) fn creaking_heart(c: &mut Context, prob: f32) {
    if c.logs.is_empty() || c.p.random.next_float() >= prob {
        return;
    }
    let mut places = c.logs.clone();
    shuffle(&mut places, c.p.random);
    let target = places
        .into_iter()
        .find(|pos| Dir::ALL.iter().all(|d| c.p.in_tag(d.from(*pos), "logs")));
    if let Some(pos) = target {
        let s = c.block(
            "minecraft:creaking_heart",
            &[("creaking_heart_state", "dormant"), ("natural", "true")],
        );
        c.set(pos, s);
    }
}
