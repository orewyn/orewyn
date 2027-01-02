//! What a plugin asks of `host:paths/query` and what comes back, with their byte forms.

use crate::world::{BlockPos, Vec3};
use alloc::string::String;
use alloc::vec::Vec;

#[cfg(feature = "serde")]
mod report;
mod wire;

#[cfg(feature = "serde")]
pub use report::{PathReport, PathRow};

/// The most paths of one plugin that wait for an answer. A call that would pass it is refused with
/// an error that starts with [`BUSY`].
pub const MAX_WAITING_PATHS: usize = 1024;

/// How the error of a refusal for too many waiting paths starts.
pub const BUSY: &str = "busy";

/// How a mob moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PathMode {
    /// Walk, step, jump and drop.
    #[default]
    Walk,
    /// Swim.
    Swim,
    /// Fly.
    Fly,
    /// A walking path, then straight up the wall towards the target, as a spider.
    Climb,
}

const MODES: [PathMode; 4] = [
    PathMode::Walk,
    PathMode::Swim,
    PathMode::Fly,
    PathMode::Climb,
];

/// One path wanted. [`PathQuery::new`] gives vanilla's defaults of a mob.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "vanilla's independent navigation flags"
)]
pub struct PathQuery {
    /// The caller's number for this query. The answer carries it.
    pub id: u32,
    /// How the mob moves.
    pub mode: PathMode,
    /// Where its feet are.
    pub feet: Vec3,
    /// The width of its box, at most 4.
    pub width: f32,
    /// The height of its box, at most 4.
    pub height: f32,
    /// The blocks it wants to reach, 1 to 8. Any one will do.
    pub targets: Vec<BlockPos>,
    /// A path reaches a target within this Manhattan distance.
    pub reach: u32,
    /// The `step_height` attribute.
    pub step_height: f32,
    /// How far it can drop: the maximum fall distance, at most 32.
    pub max_fall: u32,
    /// The maximum length of a path: the `follow_range` attribute, at most 64.
    pub follow_range: f32,
    /// It stands on a block.
    pub on_ground: bool,
    /// It is in water.
    pub in_water: bool,
    /// It swims up to stay afloat.
    pub can_float: bool,
    /// It goes through open doors.
    pub can_pass_doors: bool,
    /// It opens wooden doors.
    pub can_open_doors: bool,
    /// It walks over fences.
    pub can_walk_over_fences: bool,
    /// It can leave the water, as a dolphin does.
    pub can_breach: bool,
    /// It walks on the surface of lava, as a strider does: lava costs it nothing, and in lava it
    /// starts its path at the surface.
    pub can_walk_on_lava: bool,
    /// Costs that differ from the mode's defaults, by vanilla's path type, such as `water` or
    /// `damage_fire`. A negative cost blocks.
    pub costs: Vec<(String, f32)>,
    /// Seed of the random start cells of a small flying mob.
    pub seed: u64,
}

impl PathQuery {
    /// A mob of this size at `feet` that wants to reach `target`, with vanilla's
    /// defaults for its mode.
    #[must_use]
    pub fn new(
        id: u32,
        mode: PathMode,
        feet: impl Into<Vec3>,
        width: f32,
        height: f32,
        target: impl Into<BlockPos>,
    ) -> Self {
        let swims = mode == PathMode::Swim;
        Self {
            id,
            mode,
            feet: feet.into(),
            width,
            height,
            targets: Vec::from([target.into()]),
            reach: 1,
            step_height: 0.6,
            max_fall: 3,
            follow_range: 16.0,
            on_ground: !swims && mode != PathMode::Fly,
            in_water: swims,
            can_float: false,
            can_pass_doors: !swims,
            can_open_doors: false,
            can_walk_over_fences: false,
            can_breach: false,
            can_walk_on_lava: false,
            costs: Vec::new(),
            seed: 0,
        }
    }
}

/// A found path. It can stop short of the target.
#[derive(Debug, Clone, PartialEq)]
pub struct FoundPath {
    /// The blocks that the mob's lowest corner passes, from the start.
    pub nodes: Vec<BlockPos>,
    /// The target it leads to.
    pub target: BlockPos,
    /// Whether the end is within the reach of the target.
    pub reached: bool,
    /// Manhattan distance from the end to the target.
    pub distance: f32,
    /// For a climber: where to head once the nodes are walked.
    pub climb_to: Option<BlockPos>,
}

/// The answer to one query.
#[derive(Debug, Clone, PartialEq)]
pub struct PathAnswer {
    /// The number of the query.
    pub id: u32,
    /// The path, or none where vanilla finds none.
    pub path: Option<FoundPath>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::db::{decode, encode};

    #[test]
    fn a_query_and_an_answer_round_trip() {
        let mut query = PathQuery::new(7, PathMode::Fly, [0.5, -1.0, 2.5], 0.6, 1.8, [1, -2, 3]);
        query.costs.push(("water".into(), -1.0));
        query.can_breach = true;
        query.can_walk_on_lava = true;
        assert_eq!(
            decode::<Vec<PathQuery>>(&encode(&Vec::from([query.clone()]))),
            Some(Vec::from([query]))
        );
        let answer = PathAnswer {
            id: 7,
            path: Some(FoundPath {
                nodes: Vec::from([BlockPos::new(0, -1, 0)]),
                target: BlockPos::new(1, -2, 3),
                reached: true,
                distance: 0.0,
                climb_to: Some(BlockPos::new(1, 2, 3)),
            }),
        };
        assert_eq!(decode(&encode(&answer)), Some(answer));
    }
}

#[cfg(test)]
mod hostile {
    use proptest::prelude::*;

    use super::*;
    use crate::world::db::decode;

    proptest! {
        #[test]
        fn any_bytes_decode_without_a_panic(bytes in proptest::collection::vec(any::<u8>(), 0..256)) {
            let _ = decode::<Vec<PathQuery>>(&bytes);
            let _ = decode::<Vec<PathAnswer>>(&bytes);
        }
    }
}
