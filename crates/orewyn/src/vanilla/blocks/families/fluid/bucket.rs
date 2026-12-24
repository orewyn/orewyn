//! Vanilla's `BucketItem`: an empty bucket takes up the source that the player looks at, and a
//! bucket of water or lava puts a source down.

use orewyn_shared::world::behaviour::{Held, ItemUse, Pos, Used};
use orewyn_shared::world::ticks::Reaction;

use super::{Fluid, Kind, ray, shape};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

/// What a use of `used.item` does, if it is a bucket. A click on a block does nothing; the
/// client uses the item in the air next.
pub(crate) fn use_item(w: &World<'_>, used: &ItemUse<'_>) -> Used {
    let kind = match used.item {
        "minecraft:bucket" => None,
        "minecraft:water_bucket" => Some(Kind::Water),
        "minecraft:lava_bucket" => Some(Kind::Lava),
        _ => return Used::NotMine,
    };
    if used.clicked.is_some() {
        return Used::NotMine;
    }
    let look = (used.yaw, used.pitch);
    let Some((pos, side)) = ray::hit(w, used.eyes, look, used.reach, kind.is_none()) else {
        return Used::NotMine;
    };
    let done = match kind {
        None => fill(w, pos),
        Some(kind) => {
            let held = w.get(pos);
            // Water goes into the clicked block itself where that can be waterlogged.
            let into = shape::waterloggable(w, held) && kind == Kind::Water;
            let target = if into { pos } else { side.from(pos) };
            pour(w, target, kind).or_else(|| pour(w, side.from(target), kind))
        }
    };
    done.map_or(Used::Refused, |(at, state, item)| Used::Done {
        reaction: Reaction {
            blocks: vec![(at, state)],
            ..Reaction::default()
        },
        held: Held::Becomes(item.to_owned()),
    })
}

/// What vanilla's `pickupBlock` leaves at `pos`, and the bucket that it fills.
fn fill(w: &World<'_>, pos: Pos) -> Option<(Pos, State, &'static str)> {
    let state = w.get(pos);
    let air = w.data.air;
    let (left, item) = match w.name(state) {
        "minecraft:powder_snow" => (air, "minecraft:powder_snow_bucket"),
        "minecraft:bubble_column" => (air, "minecraft:water_bucket"),
        _ => {
            let fluid = Fluid::of(w, state).filter(|f| f.source)?;
            let item = match fluid.kind {
                Kind::Water => "minecraft:water_bucket",
                Kind::Lava => "minecraft:lava_bucket",
            };
            if w.is(state, "LiquidBlock") {
                (air, item)
            } else if shape::waterloggable(w, state) {
                (w.with(state, "waterlogged", "false"), item)
            } else {
                return None;
            }
        }
    };
    Some((pos, left, item))
}

/// Vanilla's `emptyContents` at `pos`, if the block there can take the fluid.
fn pour(w: &World<'_>, pos: Pos, kind: Kind) -> Option<(Pos, State, &'static str)> {
    let state = w.view.state(pos)?;
    let source = Fluid::source(kind);
    let waterlogs = shape::waterloggable(w, state) && kind == Kind::Water;
    let replaceable = w.flag(state, flag::REPLACEABLE) || !w.flag(state, flag::SOLID);
    let takes = waterlogs && shape::holds(w, state, source);
    if !w.flag(state, flag::AIR) && !replaceable && !takes {
        return None;
    }
    let next = if kind == Kind::Water && w.view.ultrawarm() {
        // The water boils away, and the bucket is empty all the same.
        state
    } else if waterlogs {
        w.with(state, "waterlogged", "true")
    } else {
        source.state(w)
    };
    Some((pos, next, "minecraft:bucket"))
}
