//! What is asked of pathfinding, and what comes back.

use orewyn_shared::world::BlockPos;

use super::{Malus, PathType};
use crate::kernel::EntityId;

/// How a mob moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Mode {
    /// Walk, step, jump and drop.
    Walk,
    /// Swim.
    Swim,
    /// Fly.
    Fly,
    /// Wall climbers (spiders): a walking path, then straight up the wall towards the target
    /// ([`Path::climb_to`]).
    Climb,
}

/// The parts of a mob that change its path.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "vanilla's independent navigation flags"
)]
pub struct Mover {
    /// How it moves.
    pub mode: Mode,
    /// Feet position.
    pub pos: [f64; 3],
    /// Bounding box width.
    pub width: f32,
    /// Bounding box height.
    pub height: f32,
    /// The `step_height` attribute.
    pub step_height: f32,
    /// 3 without an attack target.
    pub max_fall: i32,
    /// The `follow_range` attribute, or the longer path length that the mob
    /// requires (48 for a bee).
    pub follow_range: f32,
    /// Standing on a block.
    pub on_ground: bool,
    /// Inside water.
    pub in_water: bool,
    /// Swims up to stay afloat.
    pub can_float: bool,
    /// Goes through open doors.
    pub can_pass_doors: bool,
    /// Opens wooden doors.
    pub can_open_doors: bool,
    /// Walks over fences.
    pub can_walk_over_fences: bool,
    /// May leave the water (dolphins).
    pub can_breach: bool,
    /// Starts at the surface of the lava it is in (striders).
    pub can_walk_on_lava: bool,
    /// Costs of the path types.
    pub malus: Malus,
    /// The factor on the limit of visited nodes.
    pub visit_factor: f32,
    /// Seed for the random start cells of a small flying mob.
    pub seed: u64,
}

impl Mover {
    /// A mob with vanilla's defaults. A swimmer is in water and water costs
    /// it nothing, as for `WaterAnimal`.
    #[must_use]
    pub fn new(mode: Mode, pos: [f64; 3], width: f32, height: f32) -> Self {
        let mut malus = Malus::default();
        let swims = mode == Mode::Swim;
        if swims {
            malus.set(PathType::Water, 0.0);
        }
        Self {
            mode,
            pos,
            width,
            height,
            step_height: 0.6,
            max_fall: 3,
            follow_range: 16.0,
            on_ground: !swims && mode != Mode::Fly,
            in_water: swims,
            can_float: false,
            can_pass_doors: !swims,
            can_open_doors: false,
            can_walk_over_fences: false,
            can_breach: false,
            can_walk_on_lava: false,
            malus,
            visit_factor: 1.0,
            seed: 0,
        }
    }

    /// The follow range, at least 16.
    pub(super) fn max_length(&self) -> f32 {
        self.follow_range.max(16.0)
    }

    /// The most nodes that one search of this mob visits.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        reason = "vanilla's int times float, truncated"
    )]
    pub(super) fn max_visited(&self) -> u64 {
        let nodes = super::ctx::floor(f64::from(self.max_length() * 16.0));
        (nodes as f32 * self.visit_factor) as u64
    }
}

/// One path wanted by one entity.
#[derive(Debug, Clone, PartialEq)]
pub struct PathRequest {
    /// Who asks; a newer request of the same entity replaces the older.
    pub entity: EntityId,
    /// The mob.
    pub mover: Mover,
    /// The blocks it wants to reach; any one of them will do.
    pub targets: Vec<BlockPos>,
    /// A path reaches a target within this Manhattan distance.
    pub reach: i32,
}

/// One step of a path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathNode {
    /// The block the mob's lowest corner occupies.
    pub pos: BlockPos,
    /// What the mob finds there.
    pub kind: PathType,
    /// The extra cost of entering it.
    pub malus: f32,
}

/// A found path, possibly partial.
#[derive(Debug, Clone, PartialEq)]
pub struct Path {
    /// The nodes, from the start.
    pub nodes: Vec<PathNode>,
    /// The target it leads to (a walker's target is moved to the surface).
    pub target: BlockPos,
    /// Whether the end is within the reach of the target.
    pub reached: bool,
    /// Manhattan distance from the end to the target.
    pub distance: f32,
    /// For a climber: where to head once the nodes are walked.
    pub climb_to: Option<BlockPos>,
}
