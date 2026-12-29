//! Speleothems that fall or melt, and where they land.

use orewyn_shared::world::behaviour::{Landing, Pos, Side};
use orewyn_shared::world::ticks::Reaction;

use super::{direction, holds, is_tip, kind};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// The whole column from `pos` down falls.
pub(super) fn fall(w: &World<'_>, pos: Pos) -> Reaction {
    let mut falls = Vec::new();
    let mut at = pos;
    loop {
        let state = w.get(at);
        if direction(w, state) != Some(Side::Down) {
            break;
        }
        falls.push(at);
        if is_tip(w, state, true) {
            break;
        }
        at = Side::Down.from(at);
    }
    Reaction {
        falls,
        ..Reaction::default()
    }
}

/// Whether an icicle at `pos` is too warm.
pub(super) fn melts(w: &World<'_>, pos: Pos) -> bool {
    let lit = w.view.light(pos).is_some_and(|(_, block)| block > 4);
    let below = Side::Down.from(pos);
    let heat = [below, Side::Down.from(below)]
        .into_iter()
        .any(|p| w.tagged(w.get(p), "melts_icicle_above"));
    w.view.ultrawarm() || lit || heat
}

pub(super) fn melt(w: &World<'_>, pos: Pos, state: State) -> Reaction {
    let standing = direction(w, state) == Some(Side::Up);
    let open_below = w.get(Side::Down.from(pos)) != w.data.air;
    if standing || is_tip(w, state, true) && open_below {
        Reaction {
            breaks: vec![pos],
            ..Reaction::default()
        }
    } else {
        fall(w, pos)
    }
}

/// What a falling speleothem does: it stays only where a ceiling still holds it.
pub(crate) fn land(w: &World<'_>, pos: Pos, state: State) -> Landing {
    let holds = direction(w, state).is_some_and(|tip| holds(w, w.name(state), pos, tip));
    if holds {
        Landing::Place(vec![(pos, state)])
    } else {
        Landing::Break {
            state,
            event: Some(kind(w, state).landing),
        }
    }
}
