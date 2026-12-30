//! The scheduled tick of fire, as in vanilla. It ages, burns out, burns its neighbours and catches
//! in the air around them.

use std::collections::BTreeMap;

use crate::vanilla::worldgen::features::{State, flag};
use orewyn_shared::world::behaviour::{BlockView, Pos, Side};
use orewyn_shared::world::game_rules::FIRE_SPREAD_RADIUS_AROUND_PLAYER;
use orewyn_shared::world::ticks::{Cause, Change, Reaction, TickPriority, TickRandom};

use super::{age, aged, beside_fuel, delay, odds};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look::ORDINAL;

// ponytail: every world burns as on normal difficulty. Upgrade path: read the world's
// difficulty through `BlockView` with issue 221.
const DIFFICULTY: u32 = 2;

/// The world as it will be once the changes of this tick are applied.
struct Pending<'a> {
    view: &'a dyn BlockView,
    changes: BTreeMap<Pos, State>,
}

impl BlockView for Pending<'_> {
    fn state(&self, pos: Pos) -> Option<u32> {
        self.changes
            .get(&pos)
            .copied()
            .or_else(|| self.view.state(pos))
    }
}

/// Whether `fire_spread_radius_around_player` stops fire: no flame ages, burns or catches.
// ponytail: only 0 is applied; a positive radius burns wherever blocks tick. Upgrade path: the
// view says how near the nearest player is.
pub(super) fn fire_is_off(w: &World<'_>) -> bool {
    w.view.game_rules().int(FIRE_SPREAD_RADIUS_AROUND_PLAYER) == 0
}

/// Whether rain falls on a block or beside it.
fn near_rain(w: &World<'_>, pos: Pos) -> bool {
    let beside = [Side::West, Side::East, Side::North, Side::South];
    w.rains_at(pos) || beside.iter().any(|s| w.rains_at(s.from(pos)))
}

/// One tick of a flame.
pub(super) fn tick(w: &World<'_>, pos: Pos, state: State, random: &mut TickRandom) -> Reaction {
    let mut reaction = Reaction {
        ticks: vec![(pos, delay(random.next_below(10)), TickPriority::Normal)],
        ..Reaction::default()
    };
    if fire_is_off(w) {
        return reaction;
    }
    let below = w.get(Side::Down.from(pos));
    let forever = w
        .data
        .infiniburn
        .get(w.view.dimension_type())
        .map_or("infiniburn_overworld", String::as_str);
    let forever = w.tagged(below, forever);
    let held = w.sturdy(below, Side::Up);
    let age = age(w, state);
    let fuelled = beside_fuel(w, pos);
    if !held && !fuelled {
        reaction.blocks.push((pos, w.data.air));
        return reaction;
    }
    // Rain puts a flame out that does not burn for ever, sooner the older it is.
    if !forever && near_rain(w, pos) && random.next_below(100) < 20 + age * 3 {
        reaction.blocks.push((pos, w.data.air));
        return reaction;
    }
    let older = 15.min(age + random.next_below(3) / 2);
    if older != age {
        reaction
            .blocks
            .push((pos, w.with(state, "age", &older.to_string())));
    }
    if !forever {
        let starved = !fuelled && age > 3;
        let spent = age == 15 && random.next_below(4) == 0 && odds(w, below).0 == 0;
        if starved || (fuelled && spent) {
            reaction.blocks = vec![(pos, w.data.air)];
        }
        if !fuelled || spent {
            return reaction;
        }
    }
    let mut pending = Pending {
        view: w.view,
        changes: BTreeMap::new(),
    };
    let humid = w.humid(pos);
    burn_neighbours(w, &mut pending, pos, age, humid, random);
    catch(w, &mut pending, pos, age, humid, random);
    reaction.changes = pending
        .changes
        .into_iter()
        .map(|(to, state)| Change {
            cause: if w.view.state(to).is_some_and(|s| w.flag(s, flag::AIR)) {
                Cause::Ignite
            } else {
                Cause::Burn
            },
            from: pos,
            blocks: vec![(to, state)],
        })
        .collect();
    reaction
}

/// The blocks beside the flame burn away, or turn into fire.
fn burn_neighbours(
    w: &World<'_>,
    pending: &mut Pending<'_>,
    pos: Pos,
    age: u32,
    humid: bool,
    random: &mut TickRandom,
) {
    for side in ORDINAL {
        let to = side.from(pos);
        let level = matches!(side, Side::Down | Side::Up);
        let chance = if level { 250 } else { 300 } - if humid { 50 } else { 0 };
        let seen = World {
            view: &*pending,
            ..*w
        };
        let Some(there) = seen.view.state(to) else {
            continue;
        };
        if random.next_below(chance) >= odds(&seen, there).1 {
            continue;
        }
        let next = if random.next_below(age + 10) < 5 && !w.rains_at(to) {
            let older = 15.min(age + random.next_below(5) / 4);
            aged(&seen, to, older)
        } else {
            Some(w.data.air)
        };
        if let Some(next) = next {
            pending.changes.insert(to, next);
        }
    }
}

/// New flames in the air near blocks that can burn.
fn catch(
    w: &World<'_>,
    pending: &mut Pending<'_>,
    [x, y, z]: Pos,
    age: u32,
    humid: bool,
    random: &mut TickRandom,
) {
    for dx in -1..=1 {
        for dz in -1..=1 {
            for dy in -1..=4_i32 {
                if (dx, dy, dz) == (0, 0, 0) {
                    continue;
                }
                let to = [x + dx, y + dy, z + dz];
                catch_at(w, pending, to, dy, age, humid, random);
            }
        }
    }
}

/// A new flame at `to`, which is `dy` blocks above the flame it comes from, if it catches.
fn catch_at(
    w: &World<'_>,
    pending: &mut Pending<'_>,
    to: Pos,
    dy: i32,
    age: u32,
    humid: bool,
    random: &mut TickRandom,
) {
    let seen = World {
        view: &*pending,
        ..*w
    };
    let lure = catch_odds(&seen, to);
    if lure == 0 {
        return;
    }
    let mut chance = (lure + 40 + DIFFICULTY * 7) / (age + 30);
    if humid {
        chance /= 2;
    }
    let height = u32::try_from(dy - 1).unwrap_or(0);
    if chance == 0 || random.next_below(100 + height * 100) > chance || near_rain(w, to) {
        return;
    }
    let older = 15.min(age + random.next_below(5) / 4);
    if let Some(next) = aged(&seen, to, older) {
        pending.changes.insert(to, next);
    }
}

/// How readily fire catches at `pos`: the best odds beside it, if it is air.
fn catch_odds(w: &World<'_>, pos: Pos) -> u32 {
    let there = w.view.state(pos);
    if !there.is_some_and(|s| w.flag(s, flag::AIR)) {
        return 0;
    }
    let beside = ORDINAL.iter().map(|s| odds(w, w.get(s.from(pos))).0);
    beside.max().unwrap_or(0)
}
