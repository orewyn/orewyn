//! `block_column`.

use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::{BlockPredicate, Dir};
use crate::vanilla::worldgen::features::provider::{IntProvider, bad};
use crate::vanilla::worldgen::features::state_provider::StateProvider;

/// The config of `block_column`.
pub struct Column {
    layers: Vec<(IntProvider, StateProvider)>,
    direction: Dir,
    allowed: BlockPredicate,
    prioritize_tip: bool,
}

/// `BlockColumnFeature.truncate`: takes blocks off the layers from one end.
fn truncate(heights: &mut [i32], total: i32, new_height: i32, prioritize_tip: bool) {
    let mut remove = total - new_height;
    let mut order: Vec<usize> = (0..heights.len()).collect();
    if !prioritize_tip {
        order.reverse();
    }
    for i in order {
        let take = heights[i].min(remove);
        remove -= take;
        heights[i] -= take;
    }
}

impl Column {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let mut layers = Vec::new();
        for layer in v["layers"].as_array().into_iter().flatten() {
            layers.push((
                IntProvider::parse(&layer["height"])?,
                StateProvider::parse(lib, &layer["provider"])?,
            ));
        }
        Ok(Self {
            layers,
            direction: v["direction"]
                .as_str()
                .and_then(Dir::parse)
                .ok_or_else(|| bad("direction"))?,
            allowed: BlockPredicate::parse(&lib.shared.registry, &v["allowed_placement"])?,
            prioritize_tip: v["prioritize_tip"].as_bool().unwrap_or(false),
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let mut heights: Vec<i32> = self
            .layers
            .iter()
            .map(|(h, _)| h.sample(ctx.random))
            .collect();
        let total: i32 = heights.iter().sum();
        if total == 0 {
            return false;
        }
        let mut next = self.direction.from(origin);
        for y in 0..total {
            if !self.allowed.test(ctx.region, next) {
                truncate(&mut heights, total, y, self.prioritize_tip);
                break;
            }
            next = self.direction.from(next);
        }
        let mut pos = origin;
        for (count, (_, provider)) in heights.iter().zip(&self.layers) {
            for _ in 0..*count {
                let state = provider.get(ctx.region, ctx.random, pos);
                ctx.region.set(pos[0], pos[1], pos[2], state);
                pos = self.direction.from(pos);
            }
        }
        true
    }
}
