//! Blocks that hold several of one item: snow layers, candles, sea pickles and turtle eggs.

use crate::vanilla::worldgen::features::State;
use orewyn_shared::world::behaviour::{Pos, Side};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;

/// Whether `there` is the block of the item and holds fewer than `most`.
fn room(cx: &Place<'_>, there: State, key: &str, most: u8) -> bool {
    cx.is_own(there) && cx.w.prop(there, key).parse::<u8>().is_ok_and(|n| n < most)
}

/// The state with one more, or the first one.
fn add(cx: &Place<'_>, key: &str) -> Option<Vec<(Pos, State)>> {
    let there = cx.there();
    let state = if cx.is_own(there) {
        let n = cx.w.prop(there, key).parse::<u8>().unwrap_or(0);
        cx.w.with(there, key, &n.saturating_add(1).to_string())
    } else {
        cx.block()?
    };
    Some(vec![(cx.pos, state)])
}

/// Candles, sea pickles and turtle eggs: up to four in a block.
pub(crate) struct Counted {
    /// The property that counts them.
    key: &'static str,
    /// Whether they need a floor to carry them.
    floor: bool,
    /// Whether they break when it no longer does.
    breaks: bool,
}

// Vanilla's candle stays when its support goes: only its placement asks for one.
pub(crate) const CANDLE: Counted = Counted {
    key: "candles",
    floor: true,
    breaks: false,
};

/// Sea pickles break with their support.
pub(crate) const PICKLE: Counted = Counted {
    key: "pickles",
    floor: true,
    breaks: true,
};

/// Turtle eggs lie anywhere: vanilla asks for no support.
pub(crate) const EGG: Counted = Counted {
    key: "eggs",
    floor: false,
    breaks: true,
};

impl Family for Counted {
    fn merges(&self, cx: &Place<'_>, there: State, _: bool) -> bool {
        room(cx, there, self.key, 4)
    }

    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        add(cx, self.key)
    }

    fn breaks_unsupported(&self) -> bool {
        self.breaks
    }

    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        !self.floor || w.center_sturdy(w.get(Side::Down.from(pos)), Side::Up)
    }
}

pub(crate) struct Snow;

impl Family for Snow {
    fn merges(&self, cx: &Place<'_>, there: State, clicked: bool) -> bool {
        // A click on a side of thin snow places against it.
        room(cx, there, "layers", 8) && (!clicked || cx.face == Side::Up)
    }

    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        add(cx, "layers")
    }
}
