//! Blocks that hold several of one item: snow layers, candles, sea pickles and turtle eggs.

use crate::worldgen::features::State;
use orewyn_world::behaviour::{Pos, Side};

use crate::blocks::family::{Family, Place};
use crate::blocks::level::World;

/// Whether `there` is the block of the item and holds fewer than `most`.
fn room(cx: &Place<'_>, there: State, key: &str, most: u8) -> bool {
    cx.blocks.first().is_some_and(|b| b == cx.w.name(there))
        && cx.w.prop(there, key).parse::<u8>().is_ok_and(|n| n < most)
}

/// The state with one more, or the first one.
fn add(cx: &Place<'_>, key: &str) -> Option<Vec<(Pos, State)>> {
    let there = cx.there();
    let state = if cx.blocks.first().is_some_and(|b| b == cx.w.name(there)) {
        let n = cx.w.prop(there, key).parse::<u8>().unwrap_or(0);
        cx.w.with(there, key, &n.saturating_add(1).to_string())
    } else {
        cx.block()?
    };
    Some(vec![(cx.pos, state)])
}

macro_rules! counted {
    ($name:ident, $key:literal, $most:literal) => {
        pub(crate) struct $name;

        impl Family for $name {
            fn merges(&self, cx: &Place<'_>, there: State, _: bool) -> bool {
                room(cx, there, $key, $most)
            }

            fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
                add(cx, $key)
            }

            fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
                if side == Side::Down && !self.survives(w, pos, state) {
                    w.data.air
                } else {
                    state
                }
            }

            fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
                let below = w.get(Side::Down.from(pos));
                w.center_sturdy(below, Side::Up)
            }
        }
    };
}

counted!(Candle, "candles", 4);
counted!(Pickle, "pickles", 4);
counted!(Egg, "eggs", 4);

pub(crate) struct Snow;

impl Family for Snow {
    fn merges(&self, cx: &Place<'_>, there: State, clicked: bool) -> bool {
        // A click on a side of thin snow places against it.
        room(cx, there, "layers", 8) && (!clicked || cx.face == Side::Up)
    }

    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        add(cx, "layers")
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        if side == Side::Down && !self.survives(w, pos, state) {
            w.data.air
        } else {
            state
        }
    }
}
