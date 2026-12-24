//! The content of an update and of a spawn, neutral of any protocol.

use crate::model::Moved as Movement;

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
