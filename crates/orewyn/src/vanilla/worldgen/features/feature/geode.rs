//! `geode`.

mod config;
mod crystals;
mod shape;

use self::shape::Shape;
use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::{BlockSet, parse_state};
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::provider::{IntProvider, bad};
use crate::vanilla::worldgen::features::registry::State;
use crate::vanilla::worldgen::features::state_provider::StateProvider;

/// The config of `geode`.
pub struct Geode {
    filling: StateProvider,
    inner: StateProvider,
    alternate_inner: StateProvider,
    middle: StateProvider,
    outer: StateProvider,
    placements: Vec<State>,
    cannot_replace: BlockSet,
    invalid: BlockSet,
    /// Filling, inner, middle and outer layer thickness.
    layers: [f64; 4],
    crack_chance: f64,
    crack_size: f64,
    crack_offset: i32,
    potential_chance: f32,
    alternate_chance: f32,
    require_alternate: bool,
    wall_distance: IntProvider,
    points: IntProvider,
    point_offset: IntProvider,
    offsets: (i32, i32),
    noise_multiplier: f64,
    invalid_threshold: i32,
}

impl Geode {
    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let Some(shape) = Shape::draw(self, ctx, origin) else {
            return false;
        };
        let crystals = self.shell(ctx, &shape, origin);
        self.crystals(ctx, &crystals);
        true
    }

    /// Sets a block unless it may not be replaced.
    fn safe_set(&self, ctx: &mut Ctx, [x, y, z]: [i32; 3], state: State) {
        let old = ctx.region.get(x, y, z);
        if !self.cannot_replace.contains(&ctx.region.shared, old) {
            ctx.region.set(x, y, z, state);
        }
    }
}
