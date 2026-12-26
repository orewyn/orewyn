//! What a player sits on, and what its client says about it
//! ([ADR-0569](../../../docs/adr/ADR-0569-plugins-see-rides.md)). Nothing here names a kind of
//! vehicle.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::model::Steering;

/// A vehicle, as one of its riders has it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Ride {
    /// The ID of the vehicle's type, such as `minecraft:oak_boat`.
    pub kind: String,
    /// The UUID that clients know it by.
    pub uuid: Uuid,
    /// Where the instance has it.
    pub position: [f64; 3],
    /// Whether this rider steers it.
    pub steering: bool,
}

/// Positions are finite.
impl Eq for Ride {}

impl Ride {
    /// What `host:clients/read` `riding` returns.
    #[must_use]
    pub fn to_text(&self) -> String {
        let [x, y, z] = self.position;
        let mut out = String::new();
        let _ = write!(
            out,
            "kind={}\nuuid={}\nx={x}\ny={y}\nz={z}\nsteering={}",
            self.kind, self.uuid, self.steering
        );
        out
    }
}

/// Why a player got off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DismountReason {
    /// The player sneaked.
    Sneak,
    /// The vehicle was under water for too long.
    Submerged,
    /// The vehicle threw it off, as a bubble column does.
    Thrown,
    /// The player was teleported.
    Teleport,
    /// The vehicle is gone, such as a broken boat.
    VehicleGone,
    /// The player died.
    Death,
    /// The player became a spectator.
    Spectator,
    /// The player went to another world.
    WorldChange,
}

/// A move of a vehicle that the client of its driver sends.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VehicleMove {
    /// Where the client says the vehicle is now.
    pub to: Steering,
    /// The vehicle, as the instance has it. The kernel adds it.
    pub ride: Ride,
}

impl Eq for VehicleMove {}
