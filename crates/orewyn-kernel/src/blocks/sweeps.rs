//! The way that entities went since blocks last looked at them, so that the blocks on it hear
//! of them too, as vanilla's `checkInsideBlocks` does.
//!
//! `ponytail:` one straight line from the last look to this one, where vanilla follows each
//! move axis by axis. Upgrade path: note the moves where they are made.

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::Pos;

use super::contacts::blocks_in;
use super::toucher::Toucher;
use super::touchers::Of;
use super::write::Editor;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use orewyn_shared::world::behaviour::BlockView as _;

/// The longest way along one axis that is swept. Nothing moves so far in a tick, so a longer
/// one is a jump that no teleport told of.
const FAR: f64 = 16.0;

/// What is swept, by the number that it keeps from tick to tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Mover {
    /// A player or an entity of the table.
    Entity(EntityId),
    /// A minecart of a world.
    Cart(u64),
    /// A falling block of a world.
    Fall(u64),
}

/// The lowest corner of each box at the last look.
pub(crate) type Corners = BTreeMap<Mover, [f64; 3]>;

/// A teleport sweeps nothing: forgets where `mover` was, in every world of `worlds`.
pub(crate) fn forget<'a>(worlds: impl Iterator<Item = &'a mut WorldChunks>, mover: Mover) {
    for chunks in worlds {
        chunks.live.swept.remove(&mover);
    }
}

impl State {
    /// A teleport goes to the client of `player`: its moves wait for the answer, and nothing
    /// sweeps from where it was.
    pub(crate) fn player_teleported(&mut self, player: EntityId) {
        self.actions.teleported(player);
        forget(self.chunks.values_mut(), Mover::Entity(player));
    }
}

/// Whether vanilla looks again for what is in the block when it hears of an entity, so that
/// one which only passed through does nothing to it.
fn looks_again(block: &str) -> bool {
    block.ends_with("_pressure_plate")
        || block.ends_with("_button")
        || block == "minecraft:detector_rail"
}

/// Notes each box in the blocks that it passed through since `last`, and returns where each
/// box is now.
pub(super) fn note_passed(
    editor: &mut Editor<'_>,
    boxes: &[(Toucher, Of)],
    last: &Corners,
    watched: bool,
) -> Corners {
    let mut now = Corners::new();
    for (t, of) in boxes {
        let mover = of.mover();
        now.insert(mover, t.min);
        let Some(back) = last.get(&mover).and_then(|&from| way_back(from, t.min)) else {
            continue;
        };
        let t = Toucher { back, ..*t };
        for pos in passed(t.min, t.max, back) {
            let state = editor.chunks.state(pos);
            let Some(state) = state.filter(|&s| editor.touches(s)) else {
                continue;
            };
            let registry = editor.chunks.registry();
            let block = registry.and_then(|r| r.block_name(state)).unwrap_or("");
            // `ponytail:` a watched player passes a wire without tripping it: plugins are
            // asked about a step, and it is gone before they answer. Upgrade path: hold the
            // trip for the answer.
            let held = watched && matches!(of, Of::Player(_)) && block == "minecraft:tripwire";
            if !held && !looks_again(block) {
                editor.chunks.live.passed.entry(pos).or_default().push(t);
            }
        }
    }
    now
}

/// The way from `to` back to `from`, if it is one to sweep.
pub(crate) fn way_back(from: [f64; 3], to: [f64; 3]) -> Option<[f64; 3]> {
    let back: [f64; 3] = std::array::from_fn(|a| from[a] - to[a]);
    let moved = back.iter().any(|&d| d != 0.0);
    (moved && back.iter().all(|d| d.abs() <= FAR)).then_some(back)
}

/// Whether the box from `min` to `max`, moved anywhere along `back`, overlaps the box from
/// `low` to `high`; a touching face does not.
pub(crate) fn crosses(
    (min, max, back): ([f64; 3], [f64; 3], [f64; 3]),
    (low, high): ([f64; 3], [f64; 3]),
) -> bool {
    // The part of the way, from 0 to 1, on which the boxes overlap on every axis.
    let (mut enter, mut leave) = (0.0_f64, 1.0_f64);
    for a in 0..3 {
        if back[a] == 0.0 {
            if min[a] >= high[a] || max[a] <= low[a] {
                return false;
            }
            continue;
        }
        let first = (low[a] - max[a]) / back[a];
        let last = (high[a] - min[a]) / back[a];
        enter = enter.max(first.min(last));
        leave = leave.min(first.max(last));
    }
    enter < leave
}

/// The blocks that the box passed through on its way, but is no longer in.
pub(crate) fn passed(min: [f64; 3], max: [f64; 3], back: [f64; 3]) -> impl Iterator<Item = Pos> {
    let low = std::array::from_fn(|a| min[a] + back[a].min(0.0));
    let high = std::array::from_fn(|a| max[a] + back[a].max(0.0));
    let now: Vec<Pos> = blocks_in(min, max).collect();
    blocks_in(low, high).filter(move |&pos| {
        let low = pos.map(f64::from);
        !now.contains(&pos) && crosses((min, max, back), (low, low.map(|v| v + 1.0)))
    })
}

#[cfg(test)]
mod tests {
    use super::{passed, way_back};

    #[test]
    fn a_fast_box_passes_the_blocks_between() {
        let back = way_back([0.25, 0.0, 0.25], [3.25, 0.0, 0.25]).unwrap_or_default();
        let found: Vec<_> = passed([3.25, 0.0, 0.25], [3.75, 0.5, 0.75], back).collect();
        assert_eq!(found, [[0, 0, 0], [1, 0, 0], [2, 0, 0]]);
    }

    #[test]
    fn a_diagonal_way_leaves_out_the_corners() {
        let back = [-2.0, 0.0, -2.0];
        let found: Vec<_> = passed([2.4, 0.0, 2.4], [2.6, 0.5, 2.6], back).collect();
        let both_ways = [[0, 0, 1], [1, 0, 0], [1, 0, 2], [2, 0, 1]];
        assert!(both_ways.iter().all(|p| found.contains(p)));
        assert!(![[0, 0, 2], [2, 0, 0]].iter().any(|p| found.contains(p)));
    }

    #[test]
    fn a_jump_is_not_swept() {
        assert_eq!(way_back([0.0; 3], [40.0, 0.0, 0.0]), None);
    }
}
