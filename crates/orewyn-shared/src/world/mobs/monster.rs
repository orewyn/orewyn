//! What monsters add to the mobs: who they are and what they do to doors.

use crate::world::BlockPos;

/// The ticks of work that break a wooden door.
pub const DOOR_BREAKS_IN: u32 = 240;

/// A mob that works at breaking a door.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DoorStrike {
    /// The half of the door that it hits.
    pub at: BlockPos,
    /// The ticks that it has hit it for. The value is 0 when it gives up.
    pub ticks: u32,
}

/// What sets a monster, which goes for players on sight, apart from an animal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monster {
    /// The `follow_range` attribute: how far it sees a player and calls its kind.
    pub follow_range: f64,
    /// The `armor` attribute.
    pub armor: f64,
    /// The experience of a grown one and of a baby.
    pub experience: [u32; 2],
    /// The undead take damage from healing and from Smite.
    pub undead: bool,
    /// Daylight sets it on fire.
    pub burns: bool,
    /// One that is hurt calls the others of its kind near it.
    pub alerts: bool,
}
