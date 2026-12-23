//! How far a player may have gone sideways in one tick, from its speed, its
//! yaw and the eight ways that the keys can push it.

use orewyn::satchel::geom::Vec3;

use super::around::Around;
use super::attempt::{Attempt, CURRENT, Through};
use super::body::Motion;
use super::{Claim, Span, length, sin_cos};

/// The speed attribute of a player, and what a sprint makes of it.
const WALK: f64 = 0.1;
const SPRINT: f64 = 1.3;
/// The push of a key in the air and in a fluid.
const AIR: f64 = 0.02;
/// The push on a block with friction `f` is the speed times this over `f³`.
const GRIP: f64 = 0.216_000_02;
/// The push of a sprint jump along the yaw.
const LEAP: f64 = 0.2;
/// The input of one key; two keys give 1.
const ONE_KEY: f64 = 0.98;
/// What the air leaves of the speed in one tick.
pub const AIR_DRAG: f64 = 0.91;
/// What a fluid leaves of it, at most: the speed of a sprint in water.
const FLUID_DRAG: f64 = 0.9;
/// The most a player goes sideways in something to climb.
const CLIMB: f64 = 0.15;

/// A push of the keys: left, forward, and whether a sprint can have it.
const KEYS: [(f64, f64, bool); 8] = {
    const D: f64 = core::f64::consts::FRAC_1_SQRT_2;
    [
        (0.0, ONE_KEY, true),
        (D, D, true),
        (-D, D, true),
        (ONE_KEY, 0.0, false),
        (-ONE_KEY, 0.0, false),
        (0.0, -ONE_KEY, false),
        (D, -D, false),
        (-D, -D, false),
    ]
};

/// How a move sideways fits the prediction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    /// How far the move goes past the nearest allowed one.
    pub miss: f64,
    /// The move was a sprint.
    pub sprint: bool,
}

/// The greatest push of the keys: along the ground, in the air or in a fluid.
fn push(m: &Motion, around: &Around, attempt: &Attempt) -> f64 {
    let air = AIR * SPRINT;
    match attempt.through {
        Through::Fluid => AIR,
        _ if m.may_stand => {
            let f = around.friction.lo;
            let grip = if f > 0.6 + 1e-6 {
                GRIP / (f * f * f)
            } else {
                1.0
            };
            (WALK * SPRINT * grip).max(air)
        }
        _ => air,
    }
}

/// The least that a move sideways goes past what the keys allow. `from` is
/// the speed that the tick started with: x and z.
#[must_use]
pub fn reach(
    m: &Motion,
    from: [Span; 2],
    around: &Around,
    attempt: &Attempt,
    claim: &Claim,
) -> Reach {
    let sprint_push = push(m, around, attempt);
    let (sin, cos) = sin_cos(claim.rot[0]);
    let leap = if attempt.jump { LEAP } else { 0.0 };
    let slack = if around.fluid() { CURRENT } else { 0.0 };
    let [dx, dz] = [claim.pos[0] - m.pos[0], claim.pos[2] - m.pos[2]];
    let mut best: Option<Reach> = None;
    for (left, forward, sprint) in KEYS {
        // The speed attribute follows the sprint one tick late.
        let fast = sprint || m.sprinted;
        let power = if fast {
            sprint_push
        } else {
            sprint_push / SPRINT
        };
        let leap = if sprint { leap } else { 0.0 };
        let keys = Vec3::new(left, 0.0, forward) * power;
        let x = keys.x * cos - keys.z * sin - leap * sin;
        let z = keys.z * cos + keys.x * sin + leap * cos;
        // A wall, a web or an item in use takes any part of the speed, so
        // each axis allows all from none to all of it.
        let mut wanted = [(from[0], x), (from[1], z)].map(|(v, a)| Span {
            lo: v.lo + a.min(0.0) - slack,
            hi: v.hi + a.max(0.0) + slack,
        });
        if around.climb && attempt.through == Through::Air {
            wanted = wanted.map(|v| v.map(|v| v.clamp(-CLIMB, CLIMB)));
        }
        let miss = length(wanted[0].miss(dx), wanted[1].miss(dz));
        if best.is_none_or(|b| miss < b.miss) {
            best = Some(Reach { miss, sprint });
        }
    }
    best.unwrap_or(Reach {
        miss: 0.0,
        sprint: false,
    })
}

/// What the tick leaves of a speed sideways.
#[must_use]
pub fn drag(m: &Motion, around: &Around, through: Through) -> f64 {
    match through {
        Through::Glide => 1.0,
        Through::Fluid if around.deep => FLUID_DRAG,
        Through::Air if m.stood => around.friction.hi * AIR_DRAG,
        // At the surface of a fluid the client may already be in the air.
        Through::Fluid | Through::Air => AIR_DRAG,
    }
}
