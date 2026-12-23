//! The kit's position types. They are plain values: the SDK has no `std`,
//! so it cannot use the host's own position types.

/// A block position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct BlockPos {
    /// Block x.
    pub x: i32,
    /// Block y.
    pub y: i32,
    /// Block z.
    pub z: i32,
}

impl BlockPos {
    /// A position.
    #[must_use]
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// This position moved by `dx`, `dy`, `dz`, saturating at the ends of `i32`.
    #[must_use]
    pub const fn offset(self, dx: i32, dy: i32, dz: i32) -> Self {
        Self::new(
            self.x.saturating_add(dx),
            self.y.saturating_add(dy),
            self.z.saturating_add(dz),
        )
    }

    /// The centre of the block.
    #[must_use]
    pub fn center(self) -> Vec3 {
        Vec3::new(
            f64::from(self.x) + 0.5,
            f64::from(self.y) + 0.5,
            f64::from(self.z) + 0.5,
        )
    }
}

/// A point in the world, in blocks.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Vec3 {
    /// X.
    pub x: f64,
    /// Y.
    pub y: f64,
    /// Z.
    pub z: f64,
}

impl Vec3 {
    /// A point.
    #[must_use]
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// The distance between two points.
    #[must_use]
    pub fn distance(self, o: Self) -> f64 {
        let (dx, dy, dz) = (self.x - o.x, self.y - o.y, self.z - o.z);
        libm::sqrt(dx * dx + dy * dy + dz * dz)
    }

    /// The point turned by `yaw` degrees about the vertical axis through
    /// the origin, the way Minecraft turns a player: 0 faces south (+z),
    /// 90 faces west (-x).
    #[must_use]
    pub fn rotate_yaw(self, yaw: f64) -> Self {
        let r = yaw.to_radians();
        let (s, c) = (libm::sin(r), libm::cos(r));
        Self::new(self.x * c - self.z * s, self.y, self.x * s + self.z * c)
    }

    /// The length of the point taken as a vector from the origin.
    #[must_use]
    pub fn length(self) -> f64 {
        self.distance(Self::default())
    }

    /// The vector of length 1 in the same direction; zero stays zero.
    #[must_use]
    pub fn normalized(self) -> Self {
        let l = self.length();
        if l > 0.0 { self * (1.0 / l) } else { self }
    }

    /// The point part of the way to `to`: `t` 0 is `self`, 1 is `to`.
    #[must_use]
    pub fn lerp(self, to: Self, t: f64) -> Self {
        self + (to - self) * t
    }

    /// The point turned by `degrees` about `axis` through the origin,
    /// counterclockwise when the axis points at the viewer. A zero axis
    /// leaves the point where it is.
    #[must_use]
    pub fn rotate_about(self, axis: Self, degrees: f64) -> Self {
        let k = axis.normalized();
        if k == Self::default() {
            return self;
        }
        let r = degrees.to_radians();
        let (s, c) = (libm::sin(r), libm::cos(r));
        let cross = Self::new(
            k.y * self.z - k.z * self.y,
            k.z * self.x - k.x * self.z,
            k.x * self.y - k.y * self.x,
        );
        let dot = k.x * self.x + k.y * self.y + k.z * self.z;
        self * c + cross * s + k * (dot * (1.0 - c))
    }
}

impl core::ops::Add for Vec3 {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self::new(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl core::ops::Sub for Vec3 {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self::new(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl core::ops::Mul<f64> for Vec3 {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        Self::new(self.x * k, self.y * k, self.z * k)
    }
}

/// One of the six directions a block face looks in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum Facing {
    /// -z.
    North,
    /// +z.
    South,
    /// +x.
    East,
    /// -x.
    West,
    /// +y.
    Up,
    /// -y.
    Down,
}

impl Facing {
    /// The unit step of the direction.
    #[must_use]
    pub const fn step(self) -> (i32, i32, i32) {
        match self {
            Self::North => (0, 0, -1),
            Self::South => (0, 0, 1),
            Self::East => (1, 0, 0),
            Self::West => (-1, 0, 0),
            Self::Up => (0, 1, 0),
            Self::Down => (0, -1, 0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yaw_ninety_turns_south_to_west() {
        let p = Vec3::new(0.0, 0.0, 1.0).rotate_yaw(90.0);
        assert!((p.x + 1.0).abs() < 1e-9 && p.z.abs() < 1e-9);
    }

    #[test]
    fn offset_saturates() {
        assert_eq!(BlockPos::new(i32::MAX, 0, 0).offset(1, 0, 0).x, i32::MAX);
    }
}
