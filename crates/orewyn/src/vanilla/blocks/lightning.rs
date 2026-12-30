//! What a lightning bolt does to blocks, as vanilla's `LightningBolt`: it lights fires,
//! cleans weathered copper around where it struck and makes a lightning rod spark.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::{Effect, Lightning, Pos};
use orewyn_shared::world::game_rules::FIRE_SPREAD_RADIUS_AROUND_PLAYER;
use orewyn_shared::world::ticks::{Cause, Change, Reaction, TickRandom};

use super::families::{fire, growth};
use super::level::World;
use crate::vanilla::worldgen::features::State;

/// The level event of the particles of a rod that is struck and of copper that is cleaned.
const SPARKS: i32 = 3002;
/// The places around that a step of the cleaning walk looks at.
const LOOKS: u32 = 10;

pub(super) fn strike(w: &World<'_>, pos: Pos, what: Lightning, r: &mut TickRandom) -> Reaction {
    match what {
        Lightning::Fire(extra) => flames(w, pos, extra, r),
        Lightning::Struck | Lightning::Taken => {
            let mut reaction = Reaction::default();
            sparks(w, pos, &mut reaction);
            if what == Lightning::Struck {
                clean(w, pos, r, &mut reaction);
            }
            reaction
        }
    }
}

/// A number in `-1..=1`.
fn around(r: &mut TickRandom) -> i32 {
    r.next_between(-1, 1)
}

fn flames(w: &World<'_>, pos: Pos, extra: u32, r: &mut TickRandom) -> Reaction {
    let mut reaction = Reaction::default();
    if w.view.game_rules().int(FIRE_SPREAD_RADIUS_AROUND_PLAYER) == 0 {
        return reaction;
    }
    let mut tried = vec![pos];
    tried.extend((0..extra).map(|_| pos.map(|v| v + around(r))));
    let mut lit: Vec<(Pos, u32)> = Vec::new();
    for at in tried {
        if let Some(state) = fire::can_light_air(w, at)
            && !lit.iter().any(|&(taken, _)| taken == at)
        {
            lit.push((at, state));
        }
    }
    reaction.changes = lit
        .into_iter()
        .map(|(at, state)| Change {
            cause: Cause::Spread,
            from: pos,
            blocks: vec![(at, state)],
        })
        .collect();
    reaction
}

fn level(event: i32, data: i32) -> Effect {
    Effect::Level { event, data }
}

/// A struck rod sparks along its axis.
fn sparks(w: &World<'_>, pos: Pos, reaction: &mut Reaction) {
    let state = w.get(pos);
    if !w.name(state).ends_with("lightning_rod") {
        return;
    }
    let axis = match w.prop(state, "facing") {
        "east" | "west" => 0,
        "up" | "down" => 1,
        _ => 2,
    };
    reaction.effects.push((pos, level(SPARKS, axis)));
}

/// The state of `state` with `block` in place of its own.
fn turned(w: &World<'_>, state: State, block: Option<String>) -> Option<State> {
    w.like(state, &block?)
}

/// The struck copper loses every stage, and short random walks from it take one stage off
/// what they pass. Waxed copper keeps its own, but walks start from it too.
fn clean(w: &World<'_>, struck: Pos, r: &mut TickRandom, reaction: &mut Reaction) {
    let name = w.name(w.get(struck));
    let waxed = name
        .strip_prefix("minecraft:waxed_")
        .is_some_and(|rest| growth::is_copper(&format!("minecraft:{rest}")));
    if !waxed && !growth::is_copper(name) {
        return;
    }
    let mut now: BTreeMap<Pos, State> = BTreeMap::new();
    let mut set = |now: &mut BTreeMap<Pos, State>, at, state| {
        now.insert(at, state);
        reaction.blocks.push((at, state));
    };
    if let Some(new) = turned(w, w.get(struck), growth::unaged(name)) {
        set(&mut now, struck, new);
    }
    for _ in 0..r.next_below(3) + 3 {
        let mut at = struck;
        for _ in 0..=r.next_below(8) {
            let found = (0..LOOKS).find_map(|_| {
                let next = at.map(|v| v + around(r));
                let state = now.get(&next).copied().unwrap_or_else(|| w.get(next));
                growth::is_copper(w.name(state)).then_some((next, state))
            });
            let Some((next, state)) = found else {
                break;
            };
            if let Some(new) = turned(w, state, growth::scraped(w.name(state))) {
                set(&mut now, next, new);
            }
            reaction.effects.push((next, level(SPARKS, -1)));
            at = next;
        }
    }
}
