//! Root placers: the mangrove root placer.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::placer::{Kind, Placer};
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::BlockSet;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::pos::{Pos, above, below, dist_manhattan, rel};
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::{IntProvider, bad, type_of};
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::RandomSource;

/// A `RootPlacer` (`mangrove_root_placer`).
pub struct Root {
    trunk_offset_y: IntProvider,
    roots: StateProvider,
    on_top: Option<(StateProvider, f32)>,
    can_grow_through: BlockSet,
    muddy_roots_in: BlockSet,
    muddy_roots_provider: StateProvider,
    max_width: i32,
    max_length: i32,
    skew_chance: f32,
}

impl Root {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        if type_of(v) != "mangrove_root_placer" {
            return Err(bad("root placer type"));
        }
        let m = &v["mangrove_root_placement"];
        let on_top = match v.get("above_root_placement") {
            Some(a) => Some((
                StateProvider::parse(lib, &a["above_root_provider"])?,
                java::d2f(
                    a["above_root_placement_chance"]
                        .as_f64()
                        .ok_or_else(|| bad("above_root_placement_chance"))?,
                ),
            )),
            None => None,
        };
        Ok(Self {
            trunk_offset_y: IntProvider::parse(&v["trunk_offset_y"])?,
            roots: StateProvider::parse(lib, &v["root_provider"])?,
            on_top,
            can_grow_through: BlockSet::parse(&m["can_grow_through"])?,
            muddy_roots_in: BlockSet::parse(&m["muddy_roots_in"])?,
            muddy_roots_provider: StateProvider::parse(lib, &m["muddy_roots_provider"])?,
            max_width: java::l2i(m["max_root_width"].as_i64().ok_or_else(|| bad("width"))?),
            max_length: java::l2i(m["max_root_length"].as_i64().ok_or_else(|| bad("length"))?),
            skew_chance: java::d2f(
                m["random_skew_chance"]
                    .as_f64()
                    .ok_or_else(|| bad("skew"))?,
            ),
        })
    }

    /// `getTrunkOrigin(origin, random)`.
    pub fn trunk_origin(&self, p: &mut Placer, origin: Pos) -> Pos {
        above(origin, self.trunk_offset_y.sample(p.random))
    }

    fn can_place(&self, p: &Placer, pos: Pos) -> bool {
        p.valid_tree_pos(pos) || self.can_grow_through.contains(&p.region.shared, p.get(pos))
    }

    fn place_root(&self, p: &mut Placer, pos: Pos) {
        if self.muddy_roots_in.contains(&p.region.shared, p.get(pos)) {
            let s = self.muddy_roots_provider.get(p.region, p.random, pos);
            let s = p.waterlogged(s, pos, false);
            p.put(Kind::Root, pos, s);
        } else if self.can_place(p, pos) {
            let s = self.roots.get(p.region, p.random, pos);
            let s = p.waterlogged(s, pos, false);
            p.put(Kind::Root, pos, s);
            if let Some((provider, chance)) = &self.on_top {
                let up = above(pos, 1);
                if p.random.next_float() < *chance && p.is_air(up) {
                    let s = provider.get(p.region, p.random, up);
                    let s = p.waterlogged(s, up, false);
                    p.put(Kind::Root, up, s);
                }
            }
        }
    }

    fn potential(&self, p: &mut Placer, pos: Pos, prev: Dir, origin: Pos) -> Vec<Pos> {
        let down = below(pos);
        let next_to = rel(pos, prev, 1);
        let width = dist_manhattan(pos, origin);
        let max = self.max_width;
        if width > max - 3 && width <= max {
            if p.random.next_float() < self.skew_chance {
                vec![down, below(next_to)]
            } else {
                vec![down]
            }
        } else if width > max || p.random.next_float() < self.skew_chance {
            vec![down]
        } else if p.random.next_boolean() {
            vec![next_to]
        } else {
            vec![down]
        }
    }

    fn simulate(
        &self,
        p: &mut Placer,
        pos: Pos,
        dir: Dir,
        origin: Pos,
        out: &mut Vec<Pos>,
        layer: i32,
    ) -> bool {
        if layer == self.max_length || java::count(out.len()) > self.max_length {
            return false;
        }
        for next in self.potential(p, pos, dir, origin) {
            if self.can_place(p, next) {
                out.push(next);
                if !self.simulate(p, next, dir, origin, out, layer + 1) {
                    return false;
                }
            }
        }
        true
    }

    /// Places the roots.
    pub fn place(&self, p: &mut Placer, origin: Pos, trunk_origin: Pos) -> bool {
        let mut roots = Vec::new();
        let mut column = origin;
        while column[1] < trunk_origin[1] {
            if !self.can_place(p, column) {
                return false;
            }
            column = above(column, 1);
        }
        roots.push(below(trunk_origin));
        for dir in Dir::HORIZONTAL {
            let pos = rel(trunk_origin, dir, 1);
            let mut in_dir = Vec::new();
            if !self.simulate(p, pos, dir, trunk_origin, &mut in_dir, 0) {
                return false;
            }
            roots.extend(in_dir);
            roots.push(rel(trunk_origin, dir, 1));
        }
        for pos in roots {
            self.place_root(p, pos);
        }
        true
    }
}
