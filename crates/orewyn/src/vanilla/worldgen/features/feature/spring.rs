//! `spring_feature`.

use crate::vanilla::worldgen::math::java;
use serde_json::Value;

use super::Ctx;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::blockset::BlockSet;
use crate::vanilla::worldgen::features::library::Library;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::features::provider::bad;
use crate::vanilla::worldgen::features::registry::State;

/// The config of `spring_feature`.
pub struct Spring {
    /// The legacy block of the fluid state.
    block: State,
    requires_block_below: bool,
    rock_count: i32,
    hole_count: i32,
    valid: BlockSet,
}

/// `FluidState.createLegacyBlock`: a source is level 0, a flowing fluid `8 - amount`, plus 8 when
/// falling.
fn legacy_block(lib: &Library, v: &Value) -> Result<State, DataError> {
    let id = v["id"]
        .as_str()
        .or_else(|| v["Name"].as_str())
        .unwrap_or_default();
    let name = if id.ends_with("lava") {
        "minecraft:lava"
    } else {
        "minecraft:water"
    };
    let props = if v["properties"].is_null() {
        &v["Properties"]
    } else {
        &v["properties"]
    };
    let flag = |k: &str| props[k].as_str() == Some("true");
    let source = !id.contains("flowing_") || flag("source");
    let amount: i32 = props["level"]
        .as_str()
        .and_then(|s| s.parse().ok())
        .unwrap_or(8);
    let level = if source {
        0
    } else {
        8 - amount.min(8) + if flag("falling") { 8 } else { 0 }
    };
    let registry = &lib.shared.registry;
    let default = registry.default_state(name).ok_or_else(|| bad("fluid"))?;
    Ok(registry.with(default, "level", &level.to_string()))
}

impl Spring {
    pub(super) fn parse(lib: &Library, v: &Value) -> Result<Self, DataError> {
        let int = |k: &str, d: i64| java::l2i(v[k].as_i64().unwrap_or(d));
        Ok(Self {
            block: legacy_block(lib, &v["state"])?,
            requires_block_below: v["requires_block_below"].as_bool().unwrap_or(true),
            rock_count: int("rock_count", 4),
            hole_count: int("hole_count", 1),
            valid: BlockSet::parse(&v["valid_blocks"])?,
        })
    }

    fn is_valid(&self, ctx: &Ctx, [x, y, z]: [i32; 3]) -> bool {
        self.valid
            .contains(&ctx.region.shared, ctx.region.get(x, y, z))
    }

    pub(super) fn place(&self, ctx: &mut Ctx, origin: [i32; 3]) -> bool {
        let [x, y, z] = origin;
        if !self.is_valid(ctx, Dir::Up.from(origin))
            || (self.requires_block_below && !self.is_valid(ctx, Dir::Down.from(origin)))
            || (!ctx.region.is_air(x, y, z) && !self.is_valid(ctx, origin))
        {
            return false;
        }
        let around = [Dir::West, Dir::East, Dir::North, Dir::South, Dir::Down];
        let (mut rocks, mut holes) = (0, 0);
        for dir in around {
            let at = dir.from(origin);
            rocks += i32::from(self.is_valid(ctx, at));
            holes += i32::from(ctx.region.is_air(at[0], at[1], at[2]));
        }
        if rocks != self.rock_count || holes != self.hole_count {
            return false;
        }
        ctx.region.set(x, y, z, self.block);
        // ponytail: vanilla also schedules a fluid tick, which runs after the chunk is promoted.
        // Upgrade path: keep pending ticks on the chunk when promotion is implemented.
        true
    }
}
