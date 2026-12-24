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
