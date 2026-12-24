//! A player's position and look, and its component row.

use crate::plugin::contracts::Handle;

/// Bytes in a `host:player/position` row.
pub const POSITION_SIZE: usize = 40;

/// Where a player is and where it looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Position {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub yaw: f32,
    pub pitch: f32,
}

impl Position {
    /// A position with no rotation.
    pub(crate) const fn at(spawn: (f64, f64, f64)) -> Self {
        Self {
            x: spawn.0,
            y: spawn.1,
            z: spawn.2,
            yaw: 0.0,
            pitch: 0.0,
        }
    }

    pub(crate) const fn block(&self) -> [f64; 3] {
        [self.x, self.y, self.z]
    }

    /// The position after a movement: what the packet did not say stays.
    pub(crate) fn moved(self, position: Option<[f64; 3]>, rotation: Option<[f32; 2]>) -> Self {
        let [x, y, z] = position.unwrap_or([self.x, self.y, self.z]);
        let [yaw, pitch] = rotation.unwrap_or([self.yaw, self.pitch]);
        Self {
            x,
            y,
            z,
            yaw,
            pitch,
        }
    }

    /// The row of `host:player/position`: the world handle (8 bytes), then
    /// x, y and z as f64 and yaw and pitch as f32, little endian.
    pub(crate) fn row(&self, world: Handle) -> [u8; POSITION_SIZE] {
        let mut row = [0u8; POSITION_SIZE];
        row[0..8].copy_from_slice(&world.to_bytes());
        row[8..16].copy_from_slice(&self.x.to_le_bytes());
        row[16..24].copy_from_slice(&self.y.to_le_bytes());
        row[24..32].copy_from_slice(&self.z.to_le_bytes());
        row[32..36].copy_from_slice(&self.yaw.to_le_bytes());
        row[36..40].copy_from_slice(&self.pitch.to_le_bytes());
        row
    }
}
