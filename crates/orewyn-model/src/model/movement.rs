//! A movement packet in neutral types.

use serde::{Deserialize, Serialize};

/// One movement packet. A packet that only turns has no position, one that
/// only moves has no rotation, and one that only reports flags has neither.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct Movement {
    /// The new position `[x, y, z]`, finite.
    pub position: Option<[f64; 3]>,
    /// The new look direction `[yaw, pitch]`, finite.
    pub rotation: Option<[f32; 2]>,
    /// The client says it stands on the ground.
    pub on_ground: bool,
    /// The client says it pushes against a wall.
    pub horizontal_collision: bool,
}

// NaN and infinity never get in (see `Acted::new`), so equality is total.
impl Eq for Movement {}

/// A turn of a player's own view that the client works out: by parts, or towards a point.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ViewTurn {
    /// Sets each angle of `[yaw, pitch]`, or adds to it where `relative` says so.
    Rotate {
        /// `[yaw, pitch]` in degrees, finite.
        rotation: [f32; 2],
        /// Whether the yaw and the pitch are added.
        relative: [bool; 2],
    },
    /// Looks at a point, or at an entity that the client shows.
    LookAt {
        /// Whether the player looks from its eyes, not from its feet.
        from_eyes: bool,
        /// The point, and where to look if the client does not show the entity.
        at: [f64; 3],
        /// The UUID of the entity and whether to look at its eyes.
        entity: Option<(uuid::Uuid, bool)>,
    },
}
