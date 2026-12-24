//! Scaffolding, which falls when no support is near enough.

use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// The distance from support at which scaffolding falls.
pub(crate) const UNSUPPORTED: u8 = 7;

/// Scaffolding: it holds to a support within six blocks sideways.
pub(crate) struct Scaffolding;

fn scaffolding(w: &World<'_>, state: State) -> bool {
    w.name(state) == "minecraft:scaffolding"
}

fn distance_of(w: &World<'_>, state: State) -> u8 {
    w.prop(state, "distance").parse().unwrap_or(UNSUPPORTED)
}

/// `ScaffoldingBlock.getDistance`.
pub(crate) fn distance(w: &World<'_>, pos: Pos) -> u8 {
    let below = w.get(Side::Down.from(pos));
    let mut found = UNSUPPORTED;
    if scaffolding(w, below) {
        found = distance_of(w, below);
    } else if w.sturdy(below, Side::Up) {
        return 0;
    }
    for side in [Side::North, Side::South, Side::West, Side::East] {
        let next = w.get(side.from(pos));
        if scaffolding(w, next) {
            found = found.min(distance_of(w, next).saturating_add(1));
        }
    }
    found
}

/// Where more scaffolding goes that is placed against scaffolding
/// (`ScaffoldingBlockItem.updatePlacementContext`): past the end of the row or tower that
/// starts there, at most seven blocks out.
fn end(cx: &Place<'_>) -> Option<Pos> {
    let toward = match cx.face {
        face if cx.sneaking => face,
        Side::Up => cx.look(),
        _ => Side::Up,
    };
    let mut pos = toward.from(cx.pos);
    let mut out = 0;
    while out < UNSUPPORTED {
        let state = cx.w.view.state(pos)?;
        if !scaffolding(&cx.w, state) {
            return cx.free(pos).then_some(pos);
        }
        pos = toward.from(pos);
        out += u8::from(!matches!(toward, Side::Up | Side::Down));
    }
    None
}

/// The state with its distance and whether it shows a bottom.
fn measured(w: &World<'_>, pos: Pos, state: State) -> State {
    let distance = distance(w, pos);
    let bottom = distance > 0 && !scaffolding(w, w.get(Side::Down.from(pos)));
    let state = w.with(state, "distance", &distance.to_string());
    w.with(state, "bottom", if bottom { "true" } else { "false" })
}

impl Family for Scaffolding {
    /// A click on scaffolding with more of it stays with the clicked block, to walk from there.
    fn merges(&self, cx: &Place<'_>, there: State, clicked: bool) -> bool {
        clicked && scaffolding(&cx.w, there)
    }

    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let pos = if scaffolding(&cx.w, cx.there()) {
            end(cx)?
        } else {
            cx.pos
        };
        let block = cx.state_of(cx.blocks.first()?, pos)?;
        let state = measured(&cx.w, pos, block);
        (distance_of(&cx.w, state) < UNSUPPORTED).then(|| vec![(pos, state)])
    }

    /// It does not break at once: its tick finds out.
    fn survives(&self, _: &World<'_>, _: Pos, _: State) -> bool {
        true
    }

    fn tick_after_update(&self, _: &World<'_>, _: Pos, _: State) -> Option<(u32, TickPriority)> {
        Some((1, TickPriority::Normal))
    }

    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        _: &mut TickRandom,
    ) -> Reaction {
        let next = measured(w, pos, state);
        let mut reaction = Reaction::default();
        if distance_of(w, next) < UNSUPPORTED {
            if next != state {
                reaction.blocks.push((pos, next));
            }
        } else if distance_of(w, state) == UNSUPPORTED {
            reaction.falls.push(pos);
        } else {
            // It breaks, and leaves its water behind.
            let water = w.prop(state, "waterlogged") == "true";
            let left = if water {
                "minecraft:water"
            } else {
                "minecraft:air"
            };
            let left = w.data.states.default_state(left);
            reaction.blocks.extend(left.map(|s| (pos, s)));
        }
        reaction
    }
}
