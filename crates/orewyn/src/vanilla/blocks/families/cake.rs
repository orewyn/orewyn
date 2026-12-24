//! Cakes and candle cakes: vanilla's `CakeBlock` and `CandleCakeBlock`. A click eats a slice,
//! and a candle stands on a whole cake.

use orewyn_shared::world::behaviour::{BlockUse, Effect, Held, Pos, Side, Used, Vary};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::family::Family;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

/// The last bite of a cake; the next one takes the block.
const BITES: u8 = 6;

pub(crate) struct Cake;

impl Family for Cake {
    fn survives(&self, w: &World<'_>, pos: Pos, _state: State) -> bool {
        w.flag(w.get(Side::Down.from(pos)), flag::SOLID)
    }
}

fn done(reaction: Reaction, held: Held) -> Used {
    Used::Done { reaction, held }
}

/// The candle cake that a candle turns a whole cake into.
fn with_candle(w: &World<'_>, item: &str) -> Option<State> {
    let candle = item == "minecraft:candle" || item.ends_with("_candle");
    let block = candle.then(|| format!("{item}_cake"))?;
    w.data.states.default_state(&block)
}

fn add_candle(w: &World<'_>, pos: Pos, state: State) -> Used {
    let sound = w
        .data
        .sounds
        .named("block.cake.add_candle", 1.0, (1.0, Vary::No));
    let reaction = Reaction {
        blocks: vec![(pos, state)],
        effects: sound.into_iter().map(|s| (pos, Effect::Sound(s))).collect(),
        ..Reaction::default()
    };
    done(reaction, Held::UseOne)
}

/// Eats a slice of a cake of `bites`, and leaves what is left of it.
fn eat(w: &World<'_>, pos: Pos, cake: State, bites: u8) -> Reaction {
    let next = if bites < BITES {
        w.with(cake, "bites", &(bites + 1).to_string())
    } else {
        w.data.air
    };
    Reaction {
        blocks: vec![(pos, next)],
        eats: Some("cake"),
        ..Reaction::default()
    }
}

/// A click on a candle cake: the flame is for lighting and pinching, the cake for eating.
fn candle_cake(w: &World<'_>, used: &BlockUse<'_>, state: State) -> Used {
    let lights = matches!(
        used.item,
        Some("minecraft:flint_and_steel" | "minecraft:fire_charge")
    );
    let pinches = used.item.is_none() && used.cursor[1] > 0.5 && w.prop(state, "lit") == "true";
    let Some(cake) = w.data.states.default_state("minecraft:cake") else {
        return Used::NotMine;
    };
    if lights || pinches || !used.hungry {
        return Used::NotMine;
    }
    let name = w.name(state).trim_end_matches("_cake").to_owned();
    let reaction = Reaction {
        spills: vec![(used.pos, name)],
        ..eat(w, used.pos, cake, 0)
    };
    done(reaction, Held::Keep)
}

/// What a click does to the block at `used.pos`, if it is a cake.
pub(crate) fn use_block(w: &World<'_>, used: &BlockUse<'_>) -> Used {
    let state = w.get(used.pos);
    if w.is(state, "CandleCakeBlock") {
        return candle_cake(w, used, state);
    }
    if !w.is(state, "CakeBlock") {
        return Used::NotMine;
    }
    let bites: u8 = w.prop(state, "bites").parse().unwrap_or(0);
    let candle = used.item.and_then(|item| with_candle(w, item));
    match candle {
        Some(with) if bites == 0 => add_candle(w, used.pos, with),
        _ if used.hungry => done(eat(w, used.pos, state, bites), Held::Keep),
        _ => Used::NotMine,
    }
}
