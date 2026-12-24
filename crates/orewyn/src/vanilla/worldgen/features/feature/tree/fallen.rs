//! The `fallen_tree` feature (`FallenTreeFeature`): a stump and a log lying next to it.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use super::decorator::{Context, Decorator};
use super::placer::{Kind, Placer, Providers};
use super::posset::PosSet;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::pos::{Pos, below, rel};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::{IntProvider, bad};
use crate::vanilla::worldgen::features::registry::flag;
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::RandomSource;

/// A configured `fallen_tree` feature.
pub struct Fallen {
    providers: Providers,
    log_length: IntProvider,
    stump_decorators: Vec<Decorator>,
    log_decorators: Vec<Decorator>,
}

fn decorators(lib: &Library, v: &Value, key: &str) -> Result<Vec<Decorator>, DataError> {
    v[key]
        .as_array()
        .into_iter()
        .flatten()
        .map(|d| Decorator::parse(lib, d))
        .collect()
}

/// `isOverSolidGround`: the block below has a sturdy top face.
fn over_solid_ground(p: &Placer, pos: Pos) -> bool {
    let up = java::count(Dir::ALL.iter().position(|d| *d == Dir::Up).unwrap_or(1)).cast_unsigned();
    p.region
        .shared
        .registry
        .has(p.get(below(pos)), 1 << (flag::STURDY_SHIFT + up))
}

fn may_place_on(p: &Placer, pos: Pos) -> bool {
    p.valid_tree_pos(pos) && over_solid_ground(p, pos)
}

/// `placeLogBlock`.
fn place_log_block(p: &mut Placer, pos: Pos, axis: Option<&str>) {
    let providers = p.providers;
    let mut state = providers.trunk.get(p.region, p.random, pos);
    if let Some(a) = axis {
        state = p.with(state, "axis", a);
    }
    p.put(Kind::Trunk, pos, state);
    p.region.mark_above(pos);
}

/// `decorateLogs`.
fn decorate(p: &mut Placer, logs: &PosSet, decorators: &[Decorator]) {
    if decorators.is_empty() {
        return;
    }
    let mut c = Context {
        logs: logs.sorted_by_y(),
        leaves: Vec::new(),
        roots: Vec::new(),
        p,
    };
    for d in decorators {
        d.place(&mut c);
    }
}

fn can_place_entire_log(p: &Placer, length: i32, start: Pos, dir: Dir) -> bool {
    let mut gap = 0;
    let mut pos = start;
    for _ in 0..length {
        if !p.valid_tree_pos(pos) {
            return false;
        }
        if over_solid_ground(p, pos) {
            gap = 0;
        } else {
            gap += 1;
            if gap > 2 {
                return false;
            }
        }
        pos = rel(pos, dir, 1);
    }
    true
}

impl Fallen {
    pub(crate) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            providers: Providers {
                trunk: StateProvider::parse(
                    lib,
                    v.get("trunk_provider")
                        .ok_or_else(|| bad("trunk_provider"))?,
                )?,
                foliage: None,
                below_trunk: None,
            },
            log_length: IntProvider::parse(v.get("log_length").ok_or_else(|| bad("log_length"))?)?,
            stump_decorators: decorators(lib, v, "stump_decorators")?,
            log_decorators: decorators(lib, v, "log_decorators")?,
        })
    }

    /// `place`: always true.
    pub(crate) fn place(&self, ctx: &mut Ctx, origin: Pos) -> bool {
        let mut p = Placer::new(ctx, &self.providers);
        place_log_block(&mut p, origin, None);
        let mut stump = PosSet::default();
        stump.insert(origin);
        decorate(&mut p, &stump, &self.stump_decorators);
        let dir = Dir::random_horizontal(p.random);
        let length = self.log_length.sample(p.random) - 2;
        let distance = 2 + p.random.next_int_bounded(2);
        let mut start = rel(origin, dir, distance);
        start[1] += 1;
        for _ in 0..6 {
            if may_place_on(&p, start) {
                break;
            }
            start[1] -= 1;
        }
        if can_place_entire_log(&p, length, start, dir) {
            let mut logs = PosSet::default();
            let mut pos = start;
            for _ in 0..length {
                place_log_block(&mut p, pos, Some(dir.axis()));
                logs.insert(pos);
                pos = rel(pos, dir, 1);
            }
            decorate(&mut p, &logs, &self.log_decorators);
        }
        true
    }
}
