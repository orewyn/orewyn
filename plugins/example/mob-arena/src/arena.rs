//! The layout of the Sunken Colosseum: a sand floor of radius 18 around
//! (0, 0), a ruined wall with a mob gate at each compass point, three tiers of
//! seats and a spectators' balcony on the south side. The same code gives the
//! same world on every run and seed.

mod ground;
mod walls;

#[cfg(test)]
mod tests;

use orewyn::satchel::blueprint::Blueprint;

/// The y of the top block of the floor; fighters stand one above it.
pub const FLOOR_Y: i32 = 63;
/// Where players appear: on the balcony, looking over the arena.
pub const LOBBY: [i32; 3] = [0, 73, 22];
/// The floor blocks in front of each gate, where mobs will enter: north,
/// east, south, west.
pub const GATES: [[i32; 3]; 4] = [[0, 64, -17], [17, 64, 0], [0, 64, 17], [-17, 64, 0]];

/// Squared radii, doubled and compared with whole numbers so that no float
/// decides a block: a column is inside radius `r + 0.5` when
/// `4 * (x² + z²) <= (2r + 1)²`.
const fn within(x: i32, z: i32, r: i32) -> bool {
    4 * (x * x + z * z) <= (2 * r + 1) * (2 * r + 1)
}

/// A fixed scatter of 0 to 99 for a block, to weather the stone.
const fn scatter(x: i32, y: i32, z: i32) -> i32 {
    let mixed =
        (x.wrapping_mul(73_856_093)) ^ (y.wrapping_mul(19_349_663)) ^ (z.wrapping_mul(83_492_791));
    (mixed.unsigned_abs() % 100).cast_signed()
}

/// The whole arena.
#[must_use]
pub fn build() -> Blueprint {
    let mut b = Blueprint::new();
    ground::floor(&mut b);
    walls::wall(&mut b);
    walls::seats(&mut b);
    walls::gates(&mut b);
    ground::braziers(&mut b);
    walls::balcony(&mut b);
    b
}
