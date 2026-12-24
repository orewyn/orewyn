//! `single_block_pillar` (`SingleBlockPillarFeature`): basalt pillars, with a cap feature at
//! their end.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::library::{Library, PlacedFeature};
use crate::vanilla::worldgen::features::placed::place_placed;
use crate::vanilla::worldgen::features::predicate::{BlockPredicate, Dir};
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::state_provider::StateProvider;
use crate::vanilla::worldgen::random::RandomSource;

/// The config of `single_block_pillar`.
pub struct Pillar {
    block: StateProvider,
    can_replace: BlockPredicate,
    direction: Dir,
    chance_to_continue: f32,
    cap: Option<Arc<PlacedFeature>>,
}

impl Pillar {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        Ok(Self {
            block: StateProvider::parse(lib, &v["block"])?,
            can_replace: match v.get("can_replace") {
                Some(p) => BlockPredicate::parse(&lib.shared.registry, p)?,
                None => BlockPredicate::True,
            },
            direction: v["direction"]
                .as_str()
                .and_then(Dir::parse)
                .ok_or_else(|| bad("direction"))?,
            chance_to_continue: java::d2f(v["chance_to_continue"].as_f64().unwrap_or(1.0)),
            cap: v
                .get("cap_feature")
                .map(|f| lib.placed_from(f))
                .transpose()?,
        })
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let mut pos = origin;
        while self.can_replace.test(ctx.region, pos)
            && ctx.random.next_float() < self.chance_to_continue
            && ctx.region.in_height(pos[1])
        {
            let state = self.block.get(ctx.region, ctx.random, pos);
            ctx.region.set(pos[0], pos[1], pos[2], state);
            pos = self.direction.from(pos);
        }
        if let Some(cap) = &self.cap {
            place_placed(ctx, cap, self.direction.opposite().from(pos), None);
        }
        true
    }
}
