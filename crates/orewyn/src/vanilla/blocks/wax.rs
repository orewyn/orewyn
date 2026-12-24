//! Honeycomb waxes the copper block in front of a dispenser, as vanilla's
//! `block_transformer/honeycomb.json`: each block turns into the one named `waxed_` with the
//! same properties.

use orewyn_shared::world::behaviour::{Effect, Held, Pos, Used, Vary};
use orewyn_shared::world::ticks::Reaction;

use super::families::chest;
use super::level::World;
use super::look;
use crate::vanilla::worldgen::features::State;

/// The level event of the particles of wax.
const WAX_ON: i32 = 3003;

/// The waxed state of `state`, for copper that has one.
fn waxed(w: &World<'_>, state: State) -> Option<State> {
    let name = w.name(state).strip_prefix("minecraft:")?;
    let states = &w.data.states;
    let waxed = states.default_state(&format!("minecraft:waxed_{name}"))?;
    let text = states.text(state);
    let Some((_, properties)) = text.split_once('[') else {
        return Some(waxed);
    };
    let properties = properties.trim_end_matches(']').split(',');
    Some(
        properties
            .filter_map(|p| p.split_once('='))
            .fold(waxed, |s, (k, v)| w.with(s, k, v)),
    )
}

/// The other half of the double chest at `pos`.
fn other_half(w: &World<'_>, pos: Pos) -> Option<Pos> {
    let state = w.get(pos);
    let half = w.prop(state, "type");
    let facing = w.prop(state, "facing");
    matches!(half, "left" | "right").then(|| chest::joined(half, look::parse(facing)).from(pos))
}

pub(super) fn dispense(w: &World<'_>, front: Pos) -> Used {
    let Some(state) = waxed(w, w.get(front)) else {
        return Used::Refused;
    };
    // Both halves of a double chest at once, so that neither sees a partner of another block.
    let other = other_half(w, front).and_then(|p| Some((p, waxed(w, w.get(p))?)));
    let sound = w
        .data
        .sounds
        .named("item.honeycomb.wax_on", 1.0, (1.0, Vary::No));
    let particles = Effect::Level {
        event: WAX_ON,
        data: 0,
    };
    Used::Done {
        reaction: Reaction {
            blocks: std::iter::once((front, state)).chain(other).collect(),
            effects: sound
                .map(Effect::Sound)
                .into_iter()
                .chain([particles])
                .map(|e| (front, e))
                .chain(other.map(|(p, _)| (p, particles)))
                .collect(),
            ..Reaction::default()
        },
        held: Held::UseOne,
    }
}
