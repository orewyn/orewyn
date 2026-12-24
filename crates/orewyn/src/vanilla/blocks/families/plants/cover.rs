//! Huge mushroom blocks, which hide the faces between each other, and the petals and leaf
//! litter that pile up in one block.

use orewyn_shared::world::behaviour::{Held, ItemUse, Pos, Side, Used};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::families::fluid::ray;
use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;
use crate::vanilla::worldgen::features::{State, can_survive, flag};

const FACES: [(Side, &str); 6] = [
    (Side::Down, "down"),
    (Side::Up, "up"),
    (Side::North, "north"),
    (Side::South, "south"),
    (Side::West, "west"),
    (Side::East, "east"),
];

pub(crate) struct HugeMushroom;

impl Family for HugeMushroom {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let mut state = cx.block()?;
        for (side, key) in FACES {
            let same = cx.w.same_block(cx.w.get(side.from(cx.pos)), state);
            state = cx.w.with(state, key, if same { "false" } else { "true" });
        }
        Some(vec![(cx.pos, state)])
    }

    fn update(&self, w: &World<'_>, _: Pos, state: State, side: Side, neighbour: State) -> State {
        let face = FACES.iter().find(|f| f.0 == side);
        match face {
            Some((_, key)) if w.same_block(neighbour, state) => w.with(state, key, "false"),
            _ => state,
        }
    }
}

/// Flower beds and leaf litter: up to four in a block.
pub(crate) struct Petals;

/// The property that counts them.
fn count(w: &World<'_>, state: State) -> &'static str {
    if w.is(state, "LeafLitterBlock") {
        "segment_amount"
    } else {
        "flower_amount"
    }
}

impl Family for Petals {
    fn merges(&self, cx: &Place<'_>, there: State, _: bool) -> bool {
        let same = cx.blocks.first().is_some_and(|b| b == cx.w.name(there));
        let amount = cx.w.prop(there, count(&cx.w, there)).parse::<u8>();
        same && !cx.sneaking && amount.is_ok_and(|n| n < 4)
    }

    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let there = cx.there();
        let same = cx.blocks.first().is_some_and(|b| b == cx.w.name(there));
        let state = if same {
            let key = count(&cx.w, there);
            let amount: u8 = cx.w.prop(there, key).parse().unwrap_or(1);
            cx.w.with(there, key, &amount.saturating_add(1).min(4).to_string())
        } else {
            cx.w.with(cx.block()?, "facing", look::name(cx.look().opposite()))
        };
        Some(vec![(cx.pos, state)])
    }

    fn survives(&self, w: &World<'_>, pos: Pos, state: State) -> bool {
        if w.is(state, "LeafLitterBlock") {
            let below = w.get(Side::Down.from(pos));
            w.flag(below, 1 << (flag::STURDY_SHIFT + 1))
        } else {
            can_survive(w, state, pos)
        }
    }
}

/// A lily pad placed on the water that the player looks at, which no click on a block can
/// name (`PlaceOnWaterBlockItem`).
pub(crate) fn lily_pad(w: &World<'_>, used: &ItemUse<'_>) -> Used {
    if used.item != "minecraft:lily_pad" || used.clicked.is_some() {
        return Used::NotMine;
    }
    let look = (used.yaw, used.pitch);
    let hit = ray::hit(w, used.eyes, look, used.reach, true);
    let Some(pos) = hit.map(|(water, _)| Side::Up.from(water)) else {
        return Used::NotMine;
    };
    let pad = w.data.states.default_state("minecraft:lily_pad");
    match pad.filter(|&p| w.get(pos) == w.data.air && can_survive(w, p, pos)) {
        Some(pad) => Used::Done {
            reaction: Reaction {
                blocks: vec![(pos, pad)],
                ..Reaction::default()
            },
            held: Held::UseOne,
        },
        None => Used::Refused,
    }
}
