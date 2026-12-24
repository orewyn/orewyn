//! The blob of cells that a lake takes: a 16 by 8 by 16 box.

use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{RandomSource, WorldgenRandom};

/// Which cells are inside, indexed `(x * 16 + z) * 8 + y`.
pub(super) struct Shape(Vec<bool>);

impl Shape {
    /// The union of 4 to 7 random ellipsoids.
    pub(super) fn draw(random: &mut WorldgenRandom) -> Self {
        let mut grid = vec![false; 2048];
        let spots = random.next_int_bounded(4) + 4;
        for _ in 0..spots {
            let xr = random.next_double() * 6.0 + 3.0;
            let yr = random.next_double() * 4.0 + 2.0;
            let zr = random.next_double() * 6.0 + 3.0;
            let xp = random.next_double() * (16.0 - xr - 2.0) + 1.0 + xr / 2.0;
            let yp = random.next_double() * (8.0 - yr - 4.0) + 2.0 + yr / 2.0;
            let zp = random.next_double() * (16.0 - zr - 2.0) + 1.0 + zr / 2.0;
            for x in 1..15 {
                for z in 1..15 {
                    for y in 1..7 {
                        let xd = (f64::from(x) - xp) / (xr / 2.0);
                        let yd = (f64::from(y) - yp) / (yr / 2.0);
                        let zd = (f64::from(z) - zp) / (zr / 2.0);
                        if xd * xd + yd * yd + zd * zd < 1.0 {
                            grid[java::index((x * 16 + z) * 8 + y)] = true;
                        }
                    }
                }
            }
        }
        Self(grid)
    }

    fn get(&self, [x, y, z]: [i32; 3]) -> bool {
        (0..16).contains(&x)
            && (0..8).contains(&y)
            && (0..16).contains(&z)
            && self.0[java::index((x * 16 + z) * 8 + y)]
    }

    /// The cells of the box in vanilla's loop order: x, then z, then y.
    fn cells() -> impl Iterator<Item = [i32; 3]> {
        (0..16).flat_map(|x| (0..16).flat_map(move |z| (0..8).map(move |y| [x, y, z])))
    }

    /// The cells inside.
    pub(super) fn inside(&self) -> impl Iterator<Item = [i32; 3]> + '_ {
        Self::cells().filter(|&c| self.get(c))
    }

    /// The cells outside that touch a cell inside.
    pub(super) fn border(&self) -> impl Iterator<Item = [i32; 3]> + '_ {
        Self::cells().filter(|&[x, y, z]| {
            !self.get([x, y, z])
                && [
                    [x + 1, y, z],
                    [x - 1, y, z],
                    [x, y, z + 1],
                    [x, y, z - 1],
                    [x, y + 1, z],
                    [x, y - 1, z],
                ]
                .iter()
                .any(|&n| self.get(n))
        })
    }
}
