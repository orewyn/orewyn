//! Speleothems that fall, and where they land.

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
