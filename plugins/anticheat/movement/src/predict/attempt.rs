//! How a player may have gone up or down in one tick: each attempt is a
//! vertical speed that the client may have had before the blocks stopped it.

use alloc::vec::Vec;

use super::around::Around;
use super::body::Motion;
use super::{Claim, FALL_DRAG, GRAVITY, Span, sin_cos};

/// The speed of a jump: the client's `f32`.
pub const JUMP: f64 = 0.419_999_986_886_978_15;
/// The client treats a slower vertical speed as none.
const STILL: f64 = 0.003;
/// The greatest speed down in something to climb.
const CLIMB_DOWN: f64 = 0.150_000_005_960_464_48;
/// The speed after a tick of climbing up.
const CLIMB_UP: f64 = (0.2 - GRAVITY) * FALL_DRAG;
/// The same in water.
const CLIMB_WET: f64 = 0.2 * 0.8;
/// What holding the jump key adds in a fluid.
const SWIM_UP: f64 = 0.04;
/// How much of the way to the look a swimmer turns in one tick, at most.
const SWIM_TURN: f64 = 0.085;
/// The speed of a hop out of a fluid against a wall.
const HOP: f64 = 0.3;
/// What a current adds in one tick, at most.
pub const CURRENT: f64 = 0.014;

/// What the player moves through, which decides how it goes sideways.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Through {
    /// Air, or the ground under it.
    Air,
    /// Water or lava.
    Fluid,
    /// Air, on an elytra.
    Glide,
}

/// One way that the player may have moved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Attempt {
    /// The vertical speed.
    pub rise: Span,
    /// Whether going down faster than this is not allowed either.
    pub floor: bool,
    /// What it goes through.
    pub through: Through,
    /// A jump, which a sprint pushes forward.
    pub jump: bool,
}

impl Attempt {
    const fn air(rise: Span) -> Self {
        Self {
            rise,
            floor: true,
            through: Through::Air,
            jump: false,
        }
    }
}

/// The speed at the start of a tick as the client uses it: a very slow one is none.
fn settled(rise: Span) -> Span {
    if rise.lo < STILL && rise.hi > -STILL {
        rise.with(0.0)
    } else {
        rise
    }
}

/// The speed of the next tick after going up or down at `v` in air.
#[must_use]
pub fn fall(v: f64) -> f64 {
    (v - GRAVITY) * FALL_DRAG
}

/// Every way up or down from `m`, the most likely first.
#[must_use]
pub fn attempts(m: &Motion, around: &Around, claim: &Claim, hop: bool) -> Vec<Attempt> {
    let mut all = Vec::with_capacity(4);
    let rise = settled(m.rise);
    let held = |v: Span| {
        if around.slows || m.slowed {
            v.with(0.0)
        } else {
            v
        }
    };
    let through = if around.deep {
        Through::Fluid
    } else {
        Through::Air
    };
    if around.fluid() {
        all.push(swim(rise.hi, around, claim, hop));
    }
    if !around.deep {
        let climb = |v: Span| v.with(CLIMB_UP).with(0.0).map(|v| v.max(-CLIMB_DOWN));
        all.push(Attempt::air(held(if around.climb {
            climb(rise)
        } else {
            rise
        })));
    }
    if m.may_stand {
        all.push(Attempt {
            jump: true,
            through,
            ..Attempt::air(held(around.jump.map(|factor| factor * JUMP)))
        });
    }
    if !around.deep && rise.lo <= 0.0 && rise.hi >= 0.0 {
        // The client sent nothing for a tick in which it did not move.
        all.push(Attempt::air(Span::of(fall(0.0))));
    }
    all
}

/// The way up in a fluid from the speed `v`. Down is not a cheat there.
fn swim(v: f64, around: &Around, claim: &Claim, hop: bool) -> Attempt {
    let (down, _) = sin_cos(claim.rot[1]);
    let mut up = v.max(if around.climb { CLIMB_WET } else { v }) + SWIM_UP;
    up += ((-down - up) * SWIM_TURN).max(0.0) + CURRENT;
    Attempt {
        rise: Span::of(if hop { up.max(HOP) } else { up }),
        floor: false,
        through: Through::Fluid,
        jump: false,
    }
}
