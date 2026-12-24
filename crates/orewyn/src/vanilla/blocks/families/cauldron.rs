//! Cauldrons: vanilla's `CauldronInteractions`, what a click with an item does to each.

use orewyn_shared::world::behaviour::{BlockUse, Effect, Held, ItemEdit, Pos, Side, Used, Vary};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::fluid::{Fluid, Kind};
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

/// One level of water less.
fn lower(level: u8) -> Content {
    match level {
        0 | 1 => Content::Empty,
        more => Content::Water(more - 1),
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

/// What a click leaves in the cauldron, what becomes of the item, and what is heard.
type Outcome = (Content, Held, Option<&'static str>);

fn outcome(w: &World<'_>, used: &BlockUse<'_>, content: Content) -> Option<Outcome> {
    let item = used.item?;
    let becomes = |other: &str| Held::Becomes(other.to_owned());
    let fill = |content, sound| Some((content, becomes("minecraft:bucket"), Some(sound)));
    match (item, content) {
        ("minecraft:water_bucket", _) => fill(Content::Water(3), "item.bucket.empty"),
        ("minecraft:lava_bucket", _) => fill(Content::Lava, "item.bucket.empty_lava"),
        ("minecraft:powder_snow_bucket", _) => {
            fill(Content::Snow(3), "item.bucket.empty_powder_snow")
        }
        ("minecraft:bucket", Content::Water(3)) => Some((
            Content::Empty,
            becomes("minecraft:water_bucket"),
            Some("item.bucket.fill"),
        )),
        ("minecraft:bucket", Content::Lava) => Some((
            Content::Empty,
            becomes("minecraft:lava_bucket"),
            Some("item.bucket.fill_lava"),
        )),
        ("minecraft:bucket", Content::Snow(3)) => Some((
            Content::Empty,
            becomes("minecraft:powder_snow_bucket"),
            Some("item.bucket.fill_powder_snow"),
        )),
        ("minecraft:glass_bottle", Content::Water(level)) => Some((
            lower(level),
            Held::Edited(ItemEdit::WaterBottle),
            Some("item.bottle.fill"),
        )),
        ("minecraft:potion", Content::Empty) if used.facts.water_potion => Some((
            Content::Water(1),
            becomes("minecraft:glass_bottle"),
            Some("item.bottle.empty"),
        )),
        ("minecraft:potion", Content::Water(level @ 1..=2)) if used.facts.water_potion => Some((
            Content::Water(level + 1),
            becomes("minecraft:glass_bottle"),
            Some("item.bottle.empty"),
        )),
        (_, Content::Water(level)) => {
            wash(w, used, item).map(|edit| (lower(level), Held::Edited(edit), None))
        }
        _ => None,
    }
}

/// What washing takes off an item, if there is something to wash off.
fn wash(w: &World<'_>, used: &BlockUse<'_>, item: &str) -> Option<ItemEdit> {
    if used.facts.dyed && w.data.washable.contains(item) {
        return Some(ItemEdit::Undye);
    }
    if used.facts.patterned && item.ends_with("_banner") {
        return Some(ItemEdit::PopPattern);
    }
    let dyed_box = item.ends_with("_shulker_box");
    dyed_box.then(|| ItemEdit::Transmute("minecraft:shulker_box".to_owned()))
}

/// What a click on the block at `used.pos` with the held item does, if it is a cauldron.
pub(crate) fn use_block(w: &World<'_>, used: &BlockUse<'_>) -> Used {
    let Some(content) = Content::of(w, w.get(used.pos)) else {
        return Used::NotMine;
    };
    let Some((next, held, sound)) = outcome(w, used, content) else {
        return Used::NotMine;
    };
    // Vanilla takes the click and does nothing under water.
    let hot_or_cold = matches!(next, Content::Lava | Content::Snow(_));
    if hot_or_cold && matches!(held, Held::Becomes(_)) && under_water(w, used.pos) {
        return Used::Done {
            reaction: Reaction::default(),
            held: Held::Keep,
        };
    }
    let Some(state) = next.state(w) else {
        return Used::NotMine;
    };
    let effect = sound
        .and_then(|name| w.data.sounds.named(name, 1.0, (1.0, Vary::No)))
        .map(|sound| (used.pos, Effect::Sound(sound)));
    Used::Done {
        reaction: Reaction {
            blocks: vec![(used.pos, state)],
            effects: effect.into_iter().collect(),
            ..Reaction::default()
        },
        held,
    }
}

fn under_water(w: &World<'_>, pos: Pos) -> bool {
    let above = w.get(Side::Up.from(pos));
    Fluid::of(w, above).is_some_and(|f| f.kind == Kind::Water)
}
