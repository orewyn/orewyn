//! Chorus plants and flowers, which grow into trees on end stone.

use orewyn_shared::world::behaviour::{Effect, Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use super::{breaks_soon, broken, name_at};
use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

const PLANT: &str = "minecraft:chorus_plant";
const FLOWER: &str = "minecraft:chorus_flower";
const END_STONE: &str = "minecraft:end_stone";
const SIDES: [Side; 4] = [Side::North, Side::East, Side::South, Side::West];
/// The level events of a flower that grows and one that dies.
const GREW: i32 = 1033;
const DIED: i32 = 1034;

fn air(w: &World<'_>, pos: Pos) -> bool {
    w.get(pos) == w.data.air
}

/// Whether every horizontal neighbour of `pos` but the one on `from` is air.
fn alone(w: &World<'_>, pos: Pos, from: Option<Side>) -> bool {
    SIDES
        .into_iter()
        .filter(|&s| Some(s) != from)
        .all(|s| air(w, s.from(pos)))
}

const fn key(side: Side) -> &'static str {
    match side {
        Side::Down => "down",
        Side::Up => "up",
        Side::North => "north",
        Side::South => "south",
        Side::West => "west",
        Side::East => "east",
    }
}

/// Whether a plant connects to the block on `side`.
fn joins(w: &World<'_>, pos: Pos, side: Side) -> bool {
    let next = w.get(side.from(pos));
    matches!(w.name(next), PLANT | FLOWER)
        || side == Side::Down && w.tagged(next, "supports_chorus_plant")
}

/// The plant at `pos` with its connections, and with one to each of `more`.
fn connected(w: &World<'_>, pos: Pos, more: &[Side]) -> Option<State> {
    let mut state = w.data.states.default_state(PLANT)?;
    let all = [Side::Down, Side::Up].into_iter().chain(SIDES);
    for side in all {
        let joined = more.contains(&side) || joins(w, pos, side);
        state = w.with(state, key(side), if joined { "true" } else { "false" });
    }
    Some(state)
}

pub(crate) struct ChorusPlant;

impl ChorusPlant {
    fn holds(w: &World<'_>, pos: Pos) -> bool {
        let base = |at: Pos| {
            let below = w.get(Side::Down.from(at));
            w.name(below) == PLANT || w.tagged(below, "supports_chorus_plant")
        };
        let enclosed = !air(w, Side::Up.from(pos)) && !air(w, Side::Down.from(pos));
        for side in SIDES {
            if name_at(w, pos, side) != PLANT {
                continue;
            }
            if enclosed {
                return false;
            }
            if base(side.from(pos)) {
                return true;
            }
        }
        base(pos)
    }
}

impl Family for ChorusPlant {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        Some(vec![(cx.pos, connected(&cx.w, cx.pos, &[])?)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, _: State) -> State {
        if !Self::holds(w, pos) {
            return state;
        }
        let joined = joins(w, pos, side);
        w.with(state, key(side), if joined { "true" } else { "false" })
    }

    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        Self::holds(w, pos)
    }

    fn breaks_unsupported(&self) -> bool {
        false
    }

    fn tick_after_update(&self, w: &World<'_>, pos: Pos, _: State) -> Option<(u32, TickPriority)> {
        breaks_soon(Self::holds(w, pos))
    }

    fn scheduled_tick(&self, w: &World<'_>, pos: Pos, _: State, _: &mut TickRandom) -> Reaction {
        broken(Self::holds(w, pos), pos)
    }
}

pub(crate) struct ChorusFlower;

impl ChorusFlower {
    fn holds(w: &World<'_>, pos: Pos) -> bool {
        let below = name_at(w, pos, Side::Down);
        if matches!(below, PLANT | END_STONE) {
            return true;
        }
        let mut plants = SIDES.into_iter().filter(|&s| !air(w, s.from(pos)));
        let one = plants.next();
        air(w, Side::Down.from(pos))
            && one.is_some_and(|s| name_at(w, pos, s) == PLANT)
            && plants.next().is_none()
    }
}

/// How high the flower may still climb: whether it grows up, and whether end stone is near.
fn climbs(w: &World<'_>, pos: Pos, random: &mut TickRandom) -> (bool, bool) {
    let below = name_at(w, pos, Side::Down);
    if below != PLANT {
        return (below == END_STONE || air(w, Side::Down.from(pos)), false);
    }
    let (mut height, mut stone, mut at) = (1, false, Side::Down.from(pos));
    for _ in 0..4 {
        at = Side::Down.from(at);
        match w.name(w.get(at)) {
            PLANT => height += 1,
            name => {
                stone = name == END_STONE;
                break;
            }
        }
    }
    let grows = height < 2 || height <= random.next_below(if stone { 5 } else { 4 });
    (grows, stone)
}

/// The flower grows upward or sideways, or dies.
fn grow(w: &World<'_>, pos: Pos, state: State, age: u32, random: &mut TickRandom) -> Reaction {
    let flower = |age: u32| w.with(state, "age", &age.to_string());
    let above = Side::Up.from(pos);
    let (up, stone) = climbs(w, pos, random);
    let mut blocks = Vec::new();
    let mut grown = Vec::new();
    if up && alone(w, above, None) && air(w, Side::Up.from(above)) {
        grown.push(Side::Up);
        blocks.push((above, flower(age)));
    } else if age < 4 {
        let tries = random.next_below(4) + u32::from(stone);
        for _ in 0..tries {
            let side = SIDES[random.next_below(4) as usize % 4];
            let target = side.from(pos);
            let free = air(w, target)
                && air(w, Side::Down.from(target))
                && alone(w, target, Some(side.opposite()));
            if free && !grown.contains(&side) {
                grown.push(side);
                blocks.push((target, flower(age + 1)));
            }
        }
    }
    let (next, event) = if grown.is_empty() {
        (Some(flower(5)), DIED)
    } else {
        (connected(w, pos, &grown), GREW)
    };
    blocks.extend(next.map(|s| (pos, s)));
    Reaction {
        blocks,
        effects: vec![(pos, Effect::Level { event, data: 0 })],
        ..Reaction::default()
    }
}

impl Family for ChorusFlower {
    fn survives(&self, w: &World<'_>, pos: Pos, _: State) -> bool {
        Self::holds(w, pos)
    }

    fn breaks_unsupported(&self) -> bool {
        false
    }

    fn tick_after_update(&self, w: &World<'_>, pos: Pos, _: State) -> Option<(u32, TickPriority)> {
        breaks_soon(Self::holds(w, pos))
    }

    fn scheduled_tick(&self, w: &World<'_>, pos: Pos, _: State, _: &mut TickRandom) -> Reaction {
        broken(Self::holds(w, pos), pos)
    }

    fn ticks_randomly(&self) -> bool {
        true
    }

    fn random_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        random: &mut TickRandom,
    ) -> Reaction {
        let age: u32 = w.prop(state, "age").parse().unwrap_or(5);
        if age >= 5 || !air(w, Side::Up.from(pos)) {
            return Reaction::default();
        }
        grow(w, pos, state, age, random)
    }
}
