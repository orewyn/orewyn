//! Composters: vanilla's `ComposterBlock`. Items add layers, and a full one makes bone meal.

use orewyn_shared::world::behaviour::{BlockUse, Effect, Held, Pos, Used, Vary};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::family::Family;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// The level of a composter that is full, which turns into [`READY`] after [`RIPENS`] ticks.
const FULL: u8 = 7;
const READY: u8 = 8;
const RIPENS: u32 = 20;
/// The level event of an item that goes in; its data says whether the level rose.
const FILLED: i32 = 1500;

pub(crate) struct Composter;

fn level(w: &World<'_>, state: State) -> u8 {
    w.prop(state, "level").parse().unwrap_or(0)
}

fn sound(w: &World<'_>, pos: Pos, name: &str) -> Vec<(Pos, Effect)> {
    let sound = w.data.sounds.named(name, 1.0, (1.0, Vary::No));
    sound.into_iter().map(|s| (pos, Effect::Sound(s))).collect()
}

impl Family for Composter {
    fn tick_after_update(
        &self,
        w: &World<'_>,
        _pos: Pos,
        state: State,
    ) -> Option<(u32, TickPriority)> {
        (level(w, state) == FULL).then_some((RIPENS, TickPriority::Normal))
    }

    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        _random: &mut TickRandom,
    ) -> Reaction {
        if level(w, state) != FULL {
            return Reaction::default();
        }
        Reaction {
            blocks: vec![(pos, w.with(state, "level", "8"))],
            effects: sound(w, pos, "block.composter.ready"),
            ..Reaction::default()
        }
    }
}

/// A compostable item that goes into a composter below level 8. The first layer always stays.
fn fill(w: &World<'_>, used: &BlockUse<'_>, state: State, random: &mut TickRandom) -> Used {
    let now = level(w, state);
    let chance = u64::from(used.facts.compost);
    let rises = now < FULL && (now == 0 || random.next_u64() % 100 < chance);
    let mut reaction = Reaction::default();
    if now < FULL {
        if rises {
            let next = w.with(state, "level", &(now + 1).to_string());
            reaction.blocks.push((used.pos, next));
        }
        let data = i32::from(rises);
        let event = Effect::Level {
            event: FILLED,
            data,
        };
        reaction.effects.push((used.pos, event));
    }
    let held = if now < FULL { Held::UseOne } else { Held::Keep };
    Used::Done { reaction, held }
}

/// Takes the bone meal out of a ready composter.
fn empty(w: &World<'_>, pos: Pos, state: State) -> Used {
    let reaction = Reaction {
        blocks: vec![(pos, w.with(state, "level", "0"))],
        effects: sound(w, pos, "block.composter.empty"),
        spills: vec![(pos, "minecraft:bone_meal".to_owned())],
        ..Reaction::default()
    };
    Used::Done {
        reaction,
        held: Held::Keep,
    }
}

/// What a click does to the block at `used.pos`, if it is a composter.
pub(crate) fn use_block(w: &World<'_>, used: &BlockUse<'_>, random: &mut TickRandom) -> Used {
    let state = w.get(used.pos);
    if w.name(state) != "minecraft:composter" {
        return Used::NotMine;
    }
    match level(w, state) {
        READY => empty(w, used.pos, state),
        _ if used.item.is_some() && used.facts.compost > 0 => fill(w, used, state, random),
        _ => Used::NotMine,
    }
}
