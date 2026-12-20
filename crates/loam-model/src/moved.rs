//! A position from a client ([ADR 0070](../../docs/adr/0070-positions-without-validation.md)).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// What a movement packet told the kernel about one player. A packet that
/// only moves has no rotation, and one that only turns has no position.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct PlayerMoved {
    /// Who moved.
    pub uuid: Uuid,
    /// The new position `[x, y, z]`, finite.
    pub position: Option<[f64; 3]>,
    /// The new look direction `[yaw, pitch]`, finite.
    pub rotation: Option<[f32; 2]>,
}

// NaN and infinity never get in (see `new`), so equality is total.
impl Eq for PlayerMoved {}

impl PlayerMoved {
    /// A movement, or `None` when a value is not finite: such a position has
    /// no section.
    #[must_use]
    pub fn new(uuid: Uuid, position: Option<[f64; 3]>, rotation: Option<[f32; 2]>) -> Option<Self> {
        let ok = position.is_none_or(|p| p.iter().all(|v| v.is_finite()))
            && rotation.is_none_or(|r| r.iter().all(|v| v.is_finite()));
        ok.then_some(Self {
            uuid,
            position,
            rotation,
        })
    }
}
