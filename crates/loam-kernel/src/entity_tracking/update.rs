//! The content of an update and of a spawn, neutral of any protocol.

/// An angle in degrees as the protocol's byte, vanilla's `Mth.packDegrees`.
#[allow(
    clippy::cast_possible_truncation,
    reason = "Java floors to an int and keeps the low byte"
)]
#[must_use]
pub fn pack_degrees(degrees: f32) -> u8 {
    ((degrees * 256.0 / 360.0).floor() as i32).to_le_bytes()[0]
}

/// What watchers were last told about an entity: the content of a spawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sent {
    /// The position that relative moves start from.
    pub position: [f64; 3],
    /// Packed yaw.
    pub yaw: u8,
    /// Packed pitch.
    pub pitch: u8,
    /// Packed head yaw.
    pub head_yaw: u8,
    /// Velocity.
    pub velocity: [f64; 3],
}

/// How an entity moved: one packet in vanilla's protocol.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Movement {
    /// The full state (`entity_position_sync`).
    Sync {
        /// Position.
        position: [f64; 3],
        /// Velocity.
        velocity: [f64; 3],
        /// Yaw in degrees.
        yaw: f32,
        /// Pitch in degrees.
        pitch: f32,
        /// Whether it stands on the ground.
        on_ground: bool,
    },
    /// A move from the last position, in 1/4096 of a block.
    Delta {
        /// The move along x, y and z.
        delta: [i16; 3],
        /// Packed yaw and pitch, when they are sent too.
        rotation: Option<[u8; 2]>,
        /// Whether it stands on the ground.
        on_ground: bool,
    },
    /// Rotation only.
    Rotate {
        /// Packed yaw and pitch.
        rotation: [u8; 2],
        /// Whether it stands on the ground.
        on_ground: bool,
    },
}

/// The update of one entity, the same for every watcher.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Update {
    /// A change of velocity; it goes before the movement.
    pub velocity: Option<[f64; 3]>,
    /// The movement.
    pub movement: Option<Movement>,
    /// A new packed head yaw.
    pub head_yaw: Option<u8>,
    /// Whether the changed metadata goes out now.
    pub metadata: bool,
}

impl Update {
    /// Whether there is nothing to send.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}
