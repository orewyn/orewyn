//! A direction to look in.

/// A direction to look in, in degrees.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Rotation {
    /// Around the vertical axis. 0 is south and 90 is west.
    pub yaw: f32,
    /// Up and down. -90 is straight up and 90 is straight down.
    pub pitch: f32,
}

impl Rotation {
    /// A direction.
    #[must_use]
    pub const fn new(yaw: f32, pitch: f32) -> Self {
        Self { yaw, pitch }
    }
}

impl From<[f32; 2]> for Rotation {
    fn from([yaw, pitch]: [f32; 2]) -> Self {
        Self::new(yaw, pitch)
    }
}

impl From<Rotation> for [f32; 2] {
    fn from(r: Rotation) -> Self {
        [r.yaw, r.pitch]
    }
}

#[cfg(test)]
mod tests {
    use super::Rotation;
    use crate::world::{BlockPos, ChunkPos, Vec3};

    #[test]
    fn each_position_type_converts_from_and_to_its_array() {
        assert_eq!(<[i32; 3]>::from(BlockPos::from([1, -2, 3])), [1, -2, 3]);
        assert_eq!(<[i32; 2]>::from(ChunkPos::from([4, -5])), [4, -5]);
        assert_eq!(Vec3::from([0.5, 1.0, -1.5]), Vec3::new(0.5, 1.0, -1.5));
        let point = <[f64; 3]>::from(Vec3::new(0.5, 1.0, -1.5));
        assert_eq!(
            point.map(f64::to_bits),
            [0.5_f64, 1.0, -1.5].map(f64::to_bits)
        );
        assert_eq!(Rotation::from([90.0, -10.0]), Rotation::new(90.0, -10.0));
        let turn = <[f32; 2]>::from(Rotation::new(90.0, -10.0));
        assert_eq!(turn.map(f32::to_bits), [90.0_f32, -10.0].map(f32::to_bits));
    }
}
