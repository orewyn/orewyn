//! Vanilla's `BucketItem`: an empty bucket takes up the source that the player looks at, and a
//! bucket of water or lava puts a source down. Vanilla's `BottleItem` fills a glass bottle
//! from the water source that the player looks at, which stays.

use orewyn_shared::world::behaviour::{Effect, Held, ItemEdit, ItemUse, Pos, Used, Vary};
use orewyn_shared::world::ticks::{Reaction, Released};

use super::release::{mob_of, release};
use super::{Fluid, Kind, ray, shape};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::sounds::break_effect;
use crate::vanilla::worldgen::features::{State, flag};

/// What a use of `used.item` does, if it is a bucket. A click on a block does nothing; the
/// client uses the item in the air next.
pub(crate) fn use_item(w: &World<'_>, used: &ItemUse<'_>) -> Used {
    let kind = match used.item {
        "minecraft:glass_bottle" => return fill_bottle(w, used),
        "minecraft:bucket" => None,
        "minecraft:water_bucket" => Some(Kind::Water),
        "minecraft:lava_bucket" => Some(Kind::Lava),
        item if mob_of(item).is_some() => Some(Kind::Water),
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
    used_up(done.map(|done| release(w, used.item, done)))
}

fn fill_bottle(w: &World<'_>, used: &ItemUse<'_>) -> Used {
    // As for a bucket: the client uses the bottle in the air after a click on a block.
    if used.clicked.is_some() {
        return Used::NotMine;
    }
    let look = (used.yaw, used.pitch);
    let water = ray::hit(w, used.eyes, look, used.reach, true).filter(|(pos, _)| {
        let fluid = Fluid::of(w, w.get(*pos));
        fluid.is_some_and(|f| matches!(f.kind, Kind::Water))
    });
    let Some((pos, _)) = water else {
        return Used::NotMine;
    };
    let sound = w
        .data
        .sounds
        .named("item.bottle.fill", 1.0, (1.0, Vary::No));
    Used::Done {
        reaction: Reaction {
            effects: sound
                .map(|s| (pos, Effect::PlayerSound(s)))
                .into_iter()
                .collect(),
            ..Reaction::default()
        },
        held: Held::Edited(ItemEdit::WaterBottle),
    }
}

/// What a dispenser does with a bucket at `front`: the block in front of it.
pub(crate) fn dispense(w: &World<'_>, item: &str, front: Pos) -> Used {
    let done = match item {
        "minecraft:bucket" => fill(w, front),
        "minecraft:water_bucket" => pour(w, front, Kind::Water),
        "minecraft:lava_bucket" => pour(w, front, Kind::Lava),
        "minecraft:powder_snow_bucket" => snow(w, front),
        item if mob_of(item).is_some() => pour(w, front, Kind::Water),
        _ => return Used::NotMine,
    };
    used_up(done.map(|done| release(w, item, done)))
}

/// The water at `front` fills a dispenser's glass bottle, flowing water too.
pub(crate) fn bottle(w: &World<'_>, front: Pos) -> Used {
    let fluid = Fluid::of(w, w.get(front));
    if !fluid.is_some_and(|f| matches!(f.kind, Kind::Water)) {
        return Used::Refused;
    }
    let sound = w
        .data
        .sounds
        .named("item.bottle.fill", 1.0, (1.0, Vary::No));
    Used::Done {
        reaction: Reaction {
            effects: sound
                .map(|s| (front, Effect::Sound(s)))
                .into_iter()
                .collect(),
            ..Reaction::default()
        },
        held: Held::Edited(ItemEdit::WaterBottle),
    }
}

/// Vanilla's `SolidBucketItem` at `pos`: powder snow goes into air only.
fn snow(w: &World<'_>, pos: Pos) -> Option<Done> {
    if !w.flag(w.view.state(pos)?, flag::AIR) {
        return None;
    }
    let sound = w
        .data
        .sounds
        .named("item.bucket.empty_powder_snow", 1.0, (1.0, Vary::No));
    Some(Done {
        at: pos,
        state: w.data.states.default_state("minecraft:powder_snow")?,
        item: "minecraft:bucket",
        effects: sound.map(Effect::Sound).into_iter().collect(),
        mob: None,
    })
}

fn used_up(done: Option<Done>) -> Used {
    done.map_or(Used::Refused, |done| Used::Done {
        reaction: Reaction {
            effects: done.effects.into_iter().map(|e| (done.at, e)).collect(),
            blocks: vec![(done.at, done.state)],
            releases: done
                .mob
                .map(|kind| {
                    let [x, y, z] = done.at.map(f64::from);
                    Released {
                        kind,
                        at: [x + 0.5, y, z + 0.5],
                        components: Vec::new(),
                    }
                })
                .into_iter()
                .collect(),
            ..Reaction::default()
        },
        held: Held::Becomes(done.item.to_owned()),
    })
}

/// What a bucket does: the block that changes, the bucket in the hand afterwards, and what
/// players hear and see.
pub(super) struct Done {
    at: Pos,
    state: State,
    item: &'static str,
    pub(super) effects: Vec<Effect>,
    pub(super) mob: Option<&'static str>,
}

/// What vanilla's `pickupBlock` leaves at `pos`, and the bucket that it fills.
fn fill(w: &World<'_>, pos: Pos) -> Option<Done> {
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
    let filled = match item {
        "minecraft:lava_bucket" => "item.bucket.fill_lava",
        "minecraft:powder_snow_bucket" => "item.bucket.fill_powder_snow",
        _ => "item.bucket.fill",
    };
    // Powder snow also breaks to the eye.
    let broke = (item == "minecraft:powder_snow_bucket").then(|| Effect::broken(state));
    let sound = w.data.sounds.named(filled, 1.0, (1.0, Vary::No));
    Some(Done {
        at: pos,
        state: left,
        item,
        effects: broke
            .flatten()
            .into_iter()
            .chain(sound.map(Effect::PlayerSound))
            .collect(),
        mob: None,
    })
}

/// Vanilla's `emptyContents` at `pos`, if the block there can take the fluid.
fn pour(w: &World<'_>, pos: Pos, kind: Kind) -> Option<Done> {
    let state = w.view.state(pos)?;
    let source = Fluid::source(kind);
    let waterlogs = shape::waterloggable(w, state) && kind == Kind::Water;
    let replaceable = w.flag(state, flag::REPLACEABLE) || !w.flag(state, flag::SOLID);
    let takes = waterlogs && shape::holds(w, state, source);
    if !w.flag(state, flag::AIR) && !replaceable && !takes {
        return None;
    }
    let emptied = match kind {
        Kind::Water => "item.bucket.empty",
        Kind::Lava => "item.bucket.empty_lava",
    };
    let mut broke = None;
    let mut sound = w.data.sounds.named(emptied, 1.0, (1.0, Vary::No));
    let next = if kind == Kind::Water && w.view.ultrawarm() {
        // The water boils away, and the bucket is empty all the same.
        let pitch = (2.6, Vary::Around(0.8));
        sound = w.data.sounds.named("block.fire.extinguish", 0.5, pitch);
        state
    } else if waterlogs {
        // Water puts out a campfire or a candle that it goes into.
        let wet = w.with(state, "waterlogged", "true");
        if w.prop(state, "lit") == "true" && !w.is(state, "CopperBulbBlock") {
            let pitch = (1.0, Vary::No);
            sound = w.data.sounds.named("block.fire.extinguish", 1.0, pitch);
            w.with(wet, "lit", "false")
        } else {
            wet
        }
    } else {
        // What the fluid washes away breaks.
        if !w.flag(state, flag::AIR) && !w.is(state, "LiquidBlock") && replaceable {
            broke = break_effect(w, state);
        }
        source.state(w)
    };
    Some(Done {
        at: pos,
        state: next,
        item: "minecraft:bucket",
        effects: broke.into_iter().chain(sound.map(Effect::Sound)).collect(),
        mob: None,
    })
}
