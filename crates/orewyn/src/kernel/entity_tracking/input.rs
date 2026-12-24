//! What the caller gives the tracker for one tick: a view of the store, not a
//! second entity.

use super::kind::EntityKind;
use crate::kernel::store::EntityId;

/// Facts about an entity this tick, as bits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Flags(u16);

impl Flags {
    /// The entity stands on the ground.
    pub const ON_GROUND: Self = Self(1);
    /// The entity rides another: only its rotation is sent.
    pub const RIDING: Self = Self(1 << 1);
    /// Send an update now, whatever the interval says (vanilla `needsSync`).
    pub const NEEDS_SYNC: Self = Self(1 << 2);
    /// Jump the interval counter to its next update (vanilla `syncPosition`).
    pub const SYNC_POSITION: Self = Self(1 << 3);
    /// Send the velocity now (vanilla `syncVelocity`, a knock or a push).
    pub const SYNC_VELOCITY: Self = Self(1 << 4);
    /// The metadata changed.
    pub const METADATA: Self = Self(1 << 5);
    /// Every position is sent in full.
    pub const PRECISE: Self = Self(1 << 6);
    /// The entity hit something from the side in its last move.
    pub const HIT_SIDE: Self = Self(1 << 7);
    /// The entity hit something from above or below in its last move.
    pub const HIT_VERTICAL: Self = Self(1 << 8);

    /// Whether every bit of `other` is set.
    #[must_use]
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }
}

impl std::ops::BitOr for Flags {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// One entity of the region this tick.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tracked {
    /// The store entity.
    pub id: EntityId,
    /// Its type. An unknown one is never shown.
    pub kind: EntityKind,
    /// Where it is.
    pub position: [f64; 3],
    /// Yaw in degrees.
    pub yaw: f32,
    /// Pitch in degrees.
    pub pitch: f32,
    /// Head yaw in degrees.
    pub head_yaw: f32,
    /// Velocity in blocks per tick.
    pub velocity: [f64; 3],
    /// The largest tracking range, in chunks, among its direct and indirect
    /// passengers; 0 with none. Vanilla shows a vehicle that far.
    pub passenger_range: u16,
    /// What happened to it.
    pub flags: Flags,
}

/// A player that sees entities.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Watcher {
    /// The player's entity. It never sees itself.
    pub id: EntityId,
    /// Where it is.
    pub position: [f64; 3],
    /// Its view distance in chunks, already held to the range that vanilla
    /// allows: 2 to the server's view distance.
    pub view_distance: u8,
}
