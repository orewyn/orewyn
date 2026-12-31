//! Cauldrons: what rain, snow and a stalactite put into them. A click with an item is a
//! plugin's.

use orewyn_shared::world::behaviour::{Effect, Pos};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::speleothem;
use crate::vanilla::blocks::family::Family;
use crate::vanilla::blocks::level::World;
use crate::vanilla::rules::weather::Precipitation;
use crate::vanilla::worldgen::features::State;

/// What a cauldron holds, and how much of it: 3 is full.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Content {
    Empty,
    Water(u8),
    Lava,
    Snow(u8),
}

impl Content {
    fn of(w: &World<'_>, state: State) -> Option<Self> {
        let level = || w.prop(state, "level").parse().unwrap_or(1);
        Some(match w.name(state) {
            "minecraft:cauldron" => Self::Empty,
            "minecraft:water_cauldron" => Self::Water(level()),
            "minecraft:lava_cauldron" => Self::Lava,
            "minecraft:powder_snow_cauldron" => Self::Snow(level()),
            _ => return None,
        })
    }

    fn state(self, w: &World<'_>) -> Option<State> {
        let (block, level) = match self {
            Self::Empty => ("minecraft:cauldron", None),
            Self::Water(level) => ("minecraft:water_cauldron", Some(level)),
            Self::Lava => ("minecraft:lava_cauldron", None),
            Self::Snow(level) => ("minecraft:powder_snow_cauldron", Some(level)),
        };
        let state = w.data.states.default_state(block)?;
        Some(level.map_or(state, |l| w.with(state, "level", &l.to_string())))
    }
}

/// What a stalactite drips into a cauldron.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fill {
    Water,
    Lava,
}

/// The content after one drop of `fill`; `None` where it takes none.
fn dripped(content: Content, fill: Fill) -> Option<Content> {
    match (content, fill) {
        (Content::Empty, Fill::Water) => Some(Content::Water(1)),
        (Content::Empty, Fill::Lava) => Some(Content::Lava),
        (Content::Water(level @ 1..=2), Fill::Water) => Some(Content::Water(level + 1)),
        _ => None,
    }
}

/// Whether the block of `state` is a cauldron that a drop of `fill` changes.
pub(crate) fn takes(w: &World<'_>, state: State, fill: Fill) -> bool {
    Content::of(w, state).is_some_and(|c| dripped(c, fill).is_some())
}

/// The cauldron after a weather tick while `falls` comes down on it: rain fills
/// water one time in 20, snow powder snow one time in 10.
pub(crate) fn filled(
    w: &World<'_>,
    pos: Pos,
    falls: Precipitation,
    random: &mut TickRandom,
) -> Option<State> {
    let content = Content::of(w, w.get(pos))?;
    let (chance, next) = match (content, falls) {
        (Content::Empty, Precipitation::Rain) => (20, Content::Water(1)),
        (Content::Empty, Precipitation::Snow) => (10, Content::Snow(1)),
        (Content::Water(level @ 1..=2), Precipitation::Rain) => (20, Content::Water(level + 1)),
        (Content::Snow(level @ 1..=2), Precipitation::Snow) => (10, Content::Snow(level + 1)),
        _ => return None,
    };
    (random.next_below(chance) == 0)
        .then(|| next.state(w))
        .flatten()
}

/// A cauldron, which a drop reaches by a scheduled tick.
pub(crate) struct Cauldron;

impl Family for Cauldron {
    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        _: &mut TickRandom,
    ) -> Reaction {
        let Some(fill) = speleothem::dripping(w, pos) else {
            return Reaction::default();
        };
        let next = Content::of(w, state).and_then(|c| dripped(c, fill));
        let Some(state) = next.and_then(|c| c.state(w)) else {
            return Reaction::default();
        };
        let event = if fill == Fill::Lava { 1046 } else { 1047 };
        Reaction {
            blocks: vec![(pos, state)],
            effects: vec![(pos, Effect::Level { event, data: 0 })],
            ..Reaction::default()
        }
    }
}
