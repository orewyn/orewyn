//! The collision work that one player's move packets may cause in a tick
//! ([ADR-0533](../../../../docs/adr/ADR-0533-a-budget-for-the-collision-work-of-moves.md)).

use orewyn_shared::world::physics::Aabb;

use crate::kernel::region::Position;

/// The blocks of swept boxes that one player's moves may cover in a tick. The longest
/// move that vanilla allows, a glide of 38 blocks, covers about 15,000.
// ponytail: counted from the swept box, not from the reads, each of which happens a few times
// per box. Upgrade path: count in the block reader, if a physics provider reads far more.
const BUDGET: f64 = 16_384.0;

/// The most blocks along one axis that the vanilla collision reads.
const MAX_SPAN: f64 = 65.0;

/// What one player sent since the tick began.
pub(crate) struct TickMoves {
    /// Where the player started this tick.
    pub start: Position,
    /// The move packets since.
    pub count: u32,
    swept: f64,
}

impl TickMoves {
    pub(super) fn new(start: Position) -> Self {
        Self {
            start,
            count: 0,
            swept: 0.0,
        }
    }

    /// Takes the collision check of a move from the budget, if it still fits. It is asked
    /// before any block is read.
    pub(super) fn affords(&mut self, body: Aabb, motion: [f64; 3]) -> bool {
        let swept = self.swept + blocks_of(body.expanded(motion.into()));
        let fits = swept <= BUDGET;
        if fits {
            self.swept = swept;
        }
        fits
    }
}

/// The blocks that a collision query of `area` visits, with the layer below it.
fn blocks_of(area: Aabb) -> f64 {
    let span = |axis: usize, below: f64| {
        let at = |v: [f64; 3]| v.get(axis).copied().unwrap_or_default().floor();
        (at(area.max.into()) - at(area.min.into()) + 1.0 + below).min(MAX_SPAN)
    };
    span(0, 0.0) * span(1, 1.0) * span(2, 0.0)
}
