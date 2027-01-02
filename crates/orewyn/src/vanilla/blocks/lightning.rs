//! What a lightning bolt does to blocks, as vanilla's `LightningBolt`: it lights fires
//! and makes a lightning rod spark.

use orewyn_shared::world::behaviour::{Effect, Lightning, Pos};
use orewyn_shared::world::game_rules::FIRE_SPREAD_RADIUS_AROUND_PLAYER;
use orewyn_shared::world::ticks::{Cause, Change, Reaction, TickRandom};

use super::families::fire;
use super::level::World;

/// The level event of the particles of a rod that is struck.
const SPARKS: i32 = 3002;

pub(super) fn strike(w: &World<'_>, pos: Pos, what: Lightning, r: &mut TickRandom) -> Reaction {
    match what {
        Lightning::Fire(extra) => flames(w, pos, extra, r),
        Lightning::Struck => {
            let mut reaction = Reaction::default();
            sparks(w, pos, &mut reaction);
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
