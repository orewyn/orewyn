//! Fire and soul fire: which state fire takes at a place, and where it can stay. Spreading is in
//! [`spread`], lava setting things alight in [`lava`], and lighting with an item in [`ignite`].

pub(crate) mod ignite;
pub(crate) mod lava;
mod spread;

use crate::vanilla::worldgen::features::{State, flag};
use orewyn_shared::world::behaviour::{Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::family::Family;
use crate::vanilla::blocks::level::World;

const SIDES: [Side; 6] = [
    Side::Down,
    Side::Up,
    Side::North,
    Side::South,
    Side::West,
    Side::East,
];

/// Vanilla's `getFireTickDelay`: a tick of fire is due after 30 to 39 ticks.
fn delay(random: u32) -> u32 {
    30 + random % 10
}

/// The odds of a state: `(catch, burn)`. A waterlogged block has none.
fn odds(w: &World<'_>, state: State) -> (u32, u32) {
    if w.prop(state, "waterlogged") == "true" {
        return (0, 0);
    }
    let found = w.data.flammable.get(w.name(state));
    found.copied().unwrap_or_default()
}

fn can_burn(w: &World<'_>, state: State) -> bool {
    odds(w, state).0 > 0
}

fn beside_fuel(w: &World<'_>, pos: Pos) -> bool {
    SIDES.iter().any(|s| can_burn(w, w.get(s.from(pos))))
}

/// The fire that a new flame at `pos` is: vanilla's `BaseFireBlock.getState`.
pub(crate) fn state_at(w: &World<'_>, pos: Pos) -> Option<State> {
    let below_pos = Side::Down.from(pos);
    let below = w.get(below_pos);
    if w.tagged(below, "soul_fire_base_blocks") {
        return w.data.states.default_state("minecraft:soul_fire");
    }
    let mut state = w.data.states.default_state("minecraft:fire")?;
    if can_burn(w, below) || w.sturdy(below, Side::Up) {
        return Some(state);
    }
    // Fire with nothing to stand on clings to the faces that can burn.
    for (side, face) in [
        (Side::Up, "up"),
        (Side::North, "north"),
        (Side::South, "south"),
        (Side::West, "west"),
        (Side::East, "east"),
    ] {
        let value = if can_burn(w, w.get(side.from(pos))) {
            "true"
        } else {
            "false"
        };
        state = w.with(state, face, value);
    }
    Some(state)
}

/// The fire of an explosion at `pos`, which vanilla only leaves on top of a solid block.
pub(crate) fn for_explosion(w: &World<'_>, pos: Pos) -> Option<State> {
    let there = w.view.state(pos)?;
    let below = w.get(Side::Down.from(pos));
    let stands = w.flag(there, flag::AIR) && w.sturdy(below, Side::Up);
    stands.then(|| state_at(w, pos)).flatten()
}

/// [`state_at`] with an age, for fire that keeps burning.
fn aged(w: &World<'_>, pos: Pos, age: u32) -> Option<State> {
    let state = state_at(w, pos)?;
    Some(w.with(state, "age", &age.to_string()))
}

fn age(w: &World<'_>, state: State) -> u32 {
    w.prop(state, "age").parse().unwrap_or(0)
}

/// Whether `pos` is air that a flame could stay in.
pub(crate) fn can_light_air(w: &World<'_>, pos: Pos) -> Option<State> {
    let there = w.view.state(pos)?;
    if !w.flag(there, flag::AIR) {
        return None;
    }
    let fire = state_at(w, pos)?;
    let stays = crate::vanilla::blocks::family::family(w, fire).survives(w, pos, fire);
    stays.then_some(fire)
}

/// `minecraft:fire`.
pub(crate) struct Fire;

impl Family for Fire {
    fn update(&self, w: &World<'_>, pos: Pos, state: State, _: Side, _: State) -> State {
        if !self.survives(w, pos, state) {
            return w.data.air;
        }
        aged(w, pos, age(w, state)).unwrap_or(state)
    }

    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        w.sturdy_at(pos, Side::Down) || beside_fuel(w, pos)
    }

    fn tick_after_update(
        &self,
        _: &World<'_>,
        [x, y, z]: Pos,
        state: State,
    ) -> Option<(u32, TickPriority)> {
        // The hook has no random source: the place and the state stand in for one.
        let parts = [x, y, z].map(|v| i64::from(v).cast_unsigned());
        let mut random = TickRandom::new(&[parts[0], parts[1], parts[2], u64::from(state)]);
        Some((delay(random.next_below(10)), TickPriority::Normal))
    }

    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        random: &mut TickRandom,
    ) -> Reaction {
        spread::tick(w, pos, state, random)
    }
}

/// `minecraft:soul_fire`, which stands on soul sand and soil and neither ages nor spreads.
pub(crate) struct SoulFire;

impl Family for SoulFire {
    fn update(&self, w: &World<'_>, pos: Pos, state: State, _: Side, _: State) -> State {
        if self.survives(w, pos, state) {
            state
        } else {
            w.data.air
        }
    }

    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        w.tagged(w.get(Side::Down.from(pos)), "soul_fire_base_blocks")
    }
}
