//! `multiface_growth`: glow lichen and its like.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

pub(super) mod spread;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::{BlockSet, parse_state};
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::{bad, shuffle};
use crate::vanilla::worldgen::features::registry::{State, flag};
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `multiface_growth`.
pub struct Multiface {
    /// The default state of the growth block.
    block: State,
    search_range: i32,
    /// The directions a face may point in, in vanilla's order.
    directions: Vec<Dir>,
    spread_chance: f32,
    placed_on: BlockSet,
}

impl Multiface {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let flag = |k: &str| v[k].as_bool().unwrap_or(false);
        let mut directions = Vec::new();
        if flag("can_place_on_ceiling") {
            directions.push(Dir::Up);
        }
        if flag("can_place_on_floor") {
            directions.push(Dir::Down);
        }
        if flag("can_place_on_wall") {
            directions.extend(Dir::HORIZONTAL);
        }
        if v["block"].is_null() {
            return Err(bad("multiface block"));
        }
        Ok(Self {
            block: parse_state(&lib.shared.registry, &v["block"])?,
            search_range: java::l2i(v["search_range"].as_i64().unwrap_or(10)),
            directions,
            spread_chance: java::d2f(v["chance_of_spreading"].as_f64().unwrap_or(0.5)),
            placed_on: BlockSet::parse(&v["can_be_placed_on"])?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        if !self.open(ctx, origin, true) {
            return false;
        }
        let mut search = self.directions.clone();
        shuffle(&mut search, ctx.random);
        if self.grow(ctx, origin, &search) {
            return true;
        }
        for &towards in &search {
            let mut faces: Vec<Dir> = self
                .directions
                .iter()
                .copied()
                .filter(|&d| d != towards.opposite())
                .collect();
            shuffle(&mut faces, ctx.random);
            // Vanilla looks at the same neighbour `search_range` times.
            let pos = towards.from(origin);
            for _ in 0..self.search_range {
                if !self.open(ctx, pos, false) {
                    break;
                }
                if self.grow(ctx, pos, &faces) {
                    return true;
                }
            }
        }
        false
    }

    /// Whether the position holds air or water, or (when searching) the growth block itself.
    fn open(&self, ctx: &Ctx, [x, y, z]: [i32; 3], start: bool) -> bool {
        let state = ctx.region.get(x, y, z);
        let registry = &ctx.region.shared.registry;
        registry.has(state, flag::AIR)
            || registry.name(state) == "minecraft:water"
            || (!start && registry.block_index(state) == registry.block_index(self.block))
    }

    /// `placeGrowthIfPossible`: a face against the first direction that has a block to hold it.
    fn grow(&self, ctx: &mut Ctx, pos: [i32; 3], faces: &[Dir]) -> bool {
        for &face in faces {
            let [x, y, z] = face.from(pos);
            let neighbour = ctx.region.get(x, y, z);
            if !self.placed_on.contains(&ctx.region.shared, neighbour) {
                continue;
            }
            let Some(state) = self.state_for(ctx, pos, face) else {
                return false;
            };
            ctx.region.set(pos[0], pos[1], pos[2], state);
            ctx.region.mark(pos[0], pos[1], pos[2]);
            if ctx.random.next_float() < self.spread_chance {
                self.spread(ctx, state, pos, face);
            }
            return true;
        }
        false
    }
}
