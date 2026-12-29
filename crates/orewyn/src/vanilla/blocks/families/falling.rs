//! Blocks that fall: sand, gravel, anvils, concrete powder, the dragon egg, scaffolding and
//! the suspicious blocks (vanilla's `Fallable`). A block waits for a scheduled tick after it is
//! set or a neighbour changes, and falls if what is below does not hold it.

use crate::vanilla::blocks::families::scaffolding::{self, UNSUPPORTED};
use crate::vanilla::blocks::families::speleothem;
use orewyn_shared::world::anvil::worn as worn_anvil;
use orewyn_shared::world::behaviour::{Fall, Landing, Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, flag};

/// Sand, gravel and the other blocks that only fall; the field is the delay before they do.
pub(crate) struct Falling(pub u32);

impl Family for Falling {
    fn tick_after_update(&self, _: &World<'_>, _: Pos, _: State) -> Option<(u32, TickPriority)> {
        Some((self.0, TickPriority::Normal))
    }

    fn scheduled_tick(&self, w: &World<'_>, pos: Pos, _: State, _: &mut TickRandom) -> Reaction {
        fall_if_free(w, pos)
    }
}

/// Falls when nothing below holds it.
pub(crate) fn fall_if_free(w: &World<'_>, pos: Pos) -> Reaction {
    let below = Side::Down.from(pos);
    let free = w.view.state(below).is_none_or(|s| is_free(w, s));
    Reaction {
        falls: if free { vec![pos] } else { Vec::new() },
        ..Reaction::default()
    }
}

/// Whether a block falls through the state.
fn is_free(w: &World<'_>, state: State) -> bool {
    w.flag(state, flag::AIR | flag::LIQUID | flag::REPLACEABLE) || w.tagged(state, "fire")
}

/// Concrete powder: it turns into concrete where it touches water.
pub(crate) struct ConcretePowder;

/// The concrete of a powder state.
fn concrete(w: &World<'_>, powder: State) -> Option<State> {
    let block = w.name(powder).strip_suffix("_powder")?;
    w.data.states.default_state(block)
}

fn water(w: &World<'_>, state: State) -> bool {
    w.flag(state, flag::FLUID) && !w.flag(state, flag::LAVA)
}

/// The sides where water sets powder (vanilla looks below only from water).
const WET_SIDES: [Side; 5] = [Side::Up, Side::North, Side::South, Side::West, Side::East];

/// Whether powder at `pos` turns into concrete, when `neighbour` gives what is on a side.
fn solidifies(w: &World<'_>, neighbour: impl Fn(Side) -> State) -> bool {
    WET_SIDES.into_iter().any(|side| {
        let next = neighbour(side);
        water(w, next) && !w.sturdy(next, side.opposite())
    })
}

/// The neighbours of `pos` as the view shows them.
fn around<'a>(w: &'a World<'a>, pos: Pos) -> impl Fn(Side) -> State + 'a {
    move |side| w.get(side.from(pos))
}

impl Family for ConcretePowder {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let powder = cx.block()?;
        let wet = water(&cx.w, cx.there()) || solidifies(&cx.w, around(&cx.w, cx.pos));
        let state = if wet {
            concrete(&cx.w, powder)?
        } else {
            powder
        };
        Some(vec![(cx.pos, state)])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, side: Side, neighbour: State) -> State {
        // The neighbour is what it is told of, which the view may not show yet.
        let told = |at: Side| {
            if at == side {
                neighbour
            } else {
                w.get(at.from(pos))
            }
        };
        if solidifies(w, told) {
            concrete(w, state).unwrap_or(state)
        } else {
            state
        }
    }

    fn tick_after_update(&self, _: &World<'_>, _: Pos, _: State) -> Option<(u32, TickPriority)> {
        Some((2, TickPriority::Normal))
    }

    fn scheduled_tick(&self, w: &World<'_>, pos: Pos, _: State, _: &mut TickRandom) -> Reaction {
        fall_if_free(w, pos)
    }
}

/// Whether the falling block `falling` can take the place of `there` (replaceable with an empty
/// hand).
fn gives_way(w: &World<'_>, there: State) -> bool {
    w.flag(there, flag::REPLACEABLE)
        && (w.name(there) != "minecraft:snow" || w.prop(there, "layers") == "1")
}

/// The level event of an anvil that a fall destroys.
const ANVIL_DESTROYED: i32 = 1029;

/// What a falling block does after its move.
pub(crate) fn land(w: &World<'_>, fall: &Fall, random: &mut TickRandom) -> Landing {
    let Fall { pos, state, .. } = *fall;
    let [x, y, z] = pos;
    // Powder that meets water on its way stops there.
    let water_at = w.is(state, "ConcretePowderBlock").then(|| {
        (y..=fall.from_y)
            .rev()
            .map(|y| [x, y, z])
            .find(|&p| water(w, w.get(p)) && (p == pos || w.flag(w.get(p), flag::FLUID_SOURCE)))
    });
    let water_at = water_at.flatten();
    let pos = water_at.unwrap_or(pos);
    if !fall.on_ground && water_at.is_none() {
        return Landing::Fly;
    }
    if w.is(state, "SpeleothemBlock") {
        return speleothem::land(w, pos, state);
    }
    let there = w.get(pos);
    // It waits for a piston to set its block.
    if w.name(there) == "minecraft:moving_piston" {
        return Landing::Fly;
    }
    let held = water_at.is_some() || !is_free(w, w.get(Side::Down.from(pos)));
    let stands = !w.is(state, "ScaffoldingBlock") || scaffolding::distance(w, pos) < UNSUPPORTED;
    let Some(mut state) = worn(w, state, fall.distance, random) else {
        return Landing::Destroy {
            event: Some(ANVIL_DESTROYED),
        };
    };
    // A suspicious block always breaks.
    if w.is(state, "BrushableBlock") {
        return Landing::Destroy { event: None };
    }
    if !(gives_way(w, there) && held && stands) {
        return Landing::Break { state, event: None };
    }
    if w.water_source(pos) {
        state = w.with(state, "waterlogged", "true");
    }
    if w.is(state, "ConcretePowderBlock") && (water(w, there) || solidifies(w, around(w, pos))) {
        state = concrete(w, state).unwrap_or(state);
    }
    Landing::Place(vec![(pos, state)])
}

/// An anvil that fell far may crack; `None` when a damaged one breaks.
fn worn(w: &World<'_>, state: State, distance: f64, random: &mut TickRandom) -> Option<State> {
    let steps = (distance - 1.0).ceil();
    if !w.is(state, "AnvilBlock") || steps <= 0.0 {
        return Some(state);
    }
    // 5 % and 5 % more for each step.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a small positive number of steps"
    )]
    let percent = 5 + 5 * steps.min(20.0) as u32;
    if random.next_below(100) >= percent {
        return Some(state);
    }
    let next = worn_anvil(w.name(state))?;
    let next = w.data.states.default_state(next)?;
    Some(w.with(next, "facing", w.prop(state, "facing")))
}

/// The part of its speed that a falling block keeps inside a block of `name`.
pub(crate) fn slows(name: &str) -> Option<f64> {
    match name {
        "minecraft:cobweb" => Some(0.05),
        "minecraft:powder_snow" => Some(1.5),
        _ => None,
    }
}
