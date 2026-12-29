//! Whether a fluid passes from one block into another: the walls of the two blocks, and whether
//! the block on the other side can hold the fluid.

use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::physics::Aabb;

use super::{Fluid, Kind};
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::{State, StateRegistry, Tags, flag};

/// Whether fluid can pass the wall from the block of `from` through its side `side` into the block
/// of `to`.
pub(super) fn passes(w: &World<'_>, side: Side, from: State, to: State) -> bool {
    if w.flag(from, flag::FULL_COLLISION) || w.flag(to, flag::FULL_COLLISION) {
        return false;
    }
    let (a, b) = (w.data.shapes.of(from), w.data.shapes.of(to));
    (a.is_empty() && b.is_empty()) || !faces_close(side, a, b)
}

/// Whether the faces of the two shapes that touch cover the whole square between the blocks.
fn faces_close(side: Side, from: &[Aabb], to: &[Aabb]) -> bool {
    let (axis, positive) = match side {
        Side::Down => (1, false),
        Side::Up => (1, true),
        Side::North => (2, false),
        Side::South => (2, true),
        Side::West => (0, false),
        Side::East => (0, true),
    };
    let (low, high) = if positive { (from, to) } else { (to, from) };
    let touching: Vec<&Aabb> = low
        .iter()
        .filter(|b| (<[f64; 3]>::from(b.max)[axis] - 1.0).abs() < 1.0e-7)
        .chain(
            high.iter()
                .filter(|b| <[f64; 3]>::from(b.min)[axis].abs() < 1.0e-7),
        )
        .collect();
    covers(&touching, (axis + 1) % 3, (axis + 2) % 3)
}

/// Whether the boxes, seen along the third axis, cover the unit square of the axes `u` and `v`.
fn covers(boxes: &[&Aabb], u: usize, v: usize) -> bool {
    let cells = |axis: usize| {
        let mut edges: Vec<f64> = boxes
            .iter()
            .flat_map(|b| [<[f64; 3]>::from(b.min)[axis], <[f64; 3]>::from(b.max)[axis]])
            .chain([0.0, 1.0])
            .map(|e| e.clamp(0.0, 1.0))
            .collect();
        edges.sort_by(f64::total_cmp);
        edges.dedup_by(|a, b| (*a - *b).abs() < 1.0e-7);
        edges
            .windows(2)
            .map(|w| f64::midpoint(w[0], w[1]))
            .collect::<Vec<_>>()
    };
    let inside = |b: &Aabb, axis: usize, at: f64| {
        <[f64; 3]>::from(b.min)[axis] <= at && at <= <[f64; 3]>::from(b.max)[axis]
    };
    let across = cells(v);
    cells(u).into_iter().all(|x| {
        across
            .iter()
            .all(|&y| boxes.iter().any(|b| inside(b, u, x) && inside(b, v, y)))
    })
}

/// The block holds fluids inside itself, as a waterlogged block or kelp does.
const CONTAINER: u8 = 1;
/// Whether the block can hold any fluid.
const HOLDS_ANY: u8 = 1 << 1;
/// The block has a `waterlogged` property.
const WATERLOGGABLE: u8 = 1 << 2;

/// What flowing asks of every state, worked out once: a flow looks at hundreds of blocks to
/// find its way down.
pub(crate) struct Holds(Vec<u8>);

impl Holds {
    pub(crate) fn new(states: &StateRegistry, blocks: &Tags) -> Self {
        let bits = (0..states.len()).map(|state| {
            let state = State::try_from(state).unwrap_or(State::MAX);
            let waterloggable = states.has_property(state, "waterlogged");
            let container = waterloggable
                || [
                    "KelpBlock",
                    "KelpPlantBlock",
                    "SeagrassBlock",
                    "TallSeagrassBlock",
                ]
                .iter()
                .any(|class| states.is_class(state, class));
            let washed = blocks.contains("minecraft:washed_away_by_fluids", states.name(state));
            let mut bits = 0;
            for (set, bit) in [
                (container, CONTAINER),
                (container || washed, HOLDS_ANY),
                (waterloggable, WATERLOGGABLE),
            ] {
                if set {
                    bits |= bit;
                }
            }
            bits
        });
        Self(bits.collect())
    }

    fn has(&self, state: State, bit: u8) -> bool {
        self.0.get(state as usize).is_some_and(|b| b & bit != 0)
    }
}

/// Whether the block can be waterlogged.
pub(super) fn waterloggable(w: &World<'_>, state: State) -> bool {
    w.data.holds.has(state, WATERLOGGABLE)
}

/// Whether the block can hold any fluid.
pub(super) fn holds_any(w: &World<'_>, state: State) -> bool {
    w.data.holds.has(state, HOLDS_ANY)
}

/// A block that holds fluids inside itself takes only the water source, and only if it can be
/// waterlogged.
pub(super) fn holds(w: &World<'_>, state: State, fluid: Fluid) -> bool {
    !w.data.holds.has(state, CONTAINER)
        || (waterloggable(w, state) && fluid.source && fluid.kind == Kind::Water)
}
