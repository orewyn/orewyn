//! Movement prediction: which moves the vanilla client could have made from
//! where it was, how fast it went and the blocks around it. A move outside
//! that set is a cheat, whatever its name.
//!
//! The set is a little larger than the true one wherever the instance cannot
//! know what the client did (which key, which pose), never smaller. That
//! keeps honest players out of it and leaves a cheat nothing worth having.
//!
//! The parts know nothing of the host. They ask a [`Space`], so
//! `cargo test` runs them natively:
//!
//! | Module | What it answers |
//! |---|---|
//! | [`material`] | What a block does to who touches it |
//! | [`around`] | What a player touches at a position |
//! | [`attempt`] | How the player may have gone up or down |
//! | [`run`] | How far the player may have gone sideways |
//! | [`glide`] | Where an elytra takes the player |
//! | [`body`] | A player from one tick to the next |
//! | [`step`] | One move against all of them |
//! | [`track`] | One player over time: what is forgiven and what is not |

pub mod around;
pub mod attempt;
pub mod body;
pub mod glide;
pub mod material;
pub mod run;
pub mod step;
pub mod track;

use alloc::vec::Vec;

use orewyn::satchel::geom::Vec3;
use material::Material;

/// Gravity in blocks a tick, each tick.
pub const GRAVITY: f64 = 0.08;
/// What a tick in the air leaves of the vertical speed: the client's `f32`.
pub const FALL_DRAG: f64 = 0.980_000_019_073_486_3;
/// How far a move may be from the prediction: rounding, and moves too short
/// for the client to send.
pub const EPSILON: f64 = 1e-3;

/// A box that tries to move: feet, motion, height and whether it stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Push {
    /// Where the feet are.
    pub feet: [f64; 3],
    /// How far it wants to go.
    pub motion: [f64; 3],
    /// The height of the pose.
    pub height: f32,
    /// Whether it stands on the ground.
    pub on_ground: bool,
}

/// What the instance knows around one player.
pub trait Space {
    /// How far each box gets, in order. `None` when the world has no physics.
    fn collide(&mut self, pushes: &[Push]) -> Option<Vec<[f64; 3]>>;
    /// The materials at positions, in order. `None` when a chunk is not loaded.
    fn materials(&mut self, at: &[[i32; 3]]) -> Option<Vec<Material>>;
    /// Whether the player glides with an elytra.
    fn gliding(&mut self) -> bool;
    /// How many other players are close enough to push this one.
    fn crowd(&mut self) -> u8;
}

/// One movement packet: where the client says it is now and looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Claim {
    /// The new position.
    pub pos: [f64; 3],
    /// The new yaw and pitch.
    pub rot: [f32; 2],
    /// The client says that it pushes against a wall.
    pub wall: bool,
}

/// A range that holds a value which is not known exactly.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Span {
    /// The least value.
    pub lo: f64,
    /// The greatest value.
    pub hi: f64,
}

impl Span {
    /// A range with one value.
    #[must_use]
    pub const fn of(v: f64) -> Self {
        Self { lo: v, hi: v }
    }

    /// The smallest range that also holds `v`.
    #[must_use]
    pub const fn with(self, v: f64) -> Self {
        Self {
            lo: self.lo.min(v),
            hi: self.hi.max(v),
        }
    }

    /// The smallest range that holds both.
    #[must_use]
    pub const fn hull(self, o: Self) -> Self {
        self.with(o.lo).with(o.hi)
    }

    /// Both ends, changed by a function that keeps their order.
    #[must_use]
    pub fn map(self, f: impl Fn(f64) -> f64) -> Self {
        Self {
            lo: f(self.lo),
            hi: f(self.hi),
        }
    }

    /// How far a value is outside the range.
    #[must_use]
    pub const fn miss(self, v: f64) -> f64 {
        (self.lo - v).max(v - self.hi).max(0.0)
    }
}

/// The sine and the cosine of an angle in degrees.
#[must_use]
pub fn sin_cos(degrees: f32) -> (f64, f64) {
    let v = Vec3::new(1.0, 0.0, 0.0).rotate_yaw(f64::from(degrees));
    (v.z, v.x)
}

/// The length of a flat vector.
#[must_use]
pub fn length(x: f64, z: f64) -> f64 {
    Vec3::new(x, 0.0, z).distance(Vec3::default())
}

/// The block that holds a coordinate.
#[must_use]
pub fn cell(v: f64) -> i32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a cast of a float saturates, and no world reaches the end of i32"
    )]
    let whole = v as i32;
    if f64::from(whole) > v {
        whole.saturating_sub(1)
    } else {
        whole
    }
}

#[cfg(test)]
mod space;
#[cfg(test)]
mod tests;
