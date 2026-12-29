//! How far the client of the rider who steers may move a mount, by what its plugin says of it
//! ([ADR-0736](../../../../docs/adr/ADR-0736-the-provider-of-mobs-says-how-they-are-ridden.md)).

use orewyn_shared::world::mobs::Mount;

/// The blocks a tick that a mount walks for each point of `movement_speed`. Vanilla's ground
/// and ice end at about 2.2.
const WALKS: f64 = 2.5;
/// The blocks a tick that a mount flies for each point of `flying_speed`.
const FLIES: f64 = 20.0;
/// The blocks a tick that every mount may move besides.
const SLACK: f64 = 0.1;
/// The ticks of walking that a client may send at once, as a connection that lags does.
const BURST: f64 = 10.0;
/// The blocks of one impulse on top, such as the push of a jump.
const IMPULSE: f64 = 1.0;
/// How high above its footing a mount may be besides its jump: a step and room.
const REACH: f64 = 1.25;

/// The ticks from a dash to the next, as the client counts them.
pub(crate) const DASH_TICKS: u64 = 55;
/// The blocks a tick that vanilla's dash adds for each point of `movement_speed`.
const DASH_FORWARD: f64 = 22.2222;
/// What vanilla's dash multiplies the jump strength by.
const DASH_UP: f64 = 1.4285;
/// The blocks that a dash carries a mount for each block a tick that it starts at. Air drag
/// alone ends at about 11.
const DASH_REACH: f64 = 8.0;

/// What one mount may still do.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reins {
    /// The tick of the last move.
    tick: u64,
    /// The blocks that it may move now.
    left: f64,
    /// The height that it last stood or swam at.
    footing: f64,
    /// The dash that it is in.
    leap: Option<Leap>,
}

/// What a dash lets a mount do besides.
#[derive(Debug, Clone, Copy)]
struct Leap {
    /// The tick in which it ends.
    until: u64,
    /// The blocks that it may move on top.
    left: f64,
    /// The strength of its jump.
    jump: f64,
}

/// Why a move is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TooFar {
    Fast,
    High,
}

impl Reins {
    /// The reins of a mount that stands at `height` in `tick`.
    pub(crate) fn new(mount: &Mount, tick: u64, height: f64) -> Self {
        Self {
            tick,
            left: cap(mount),
            footing: height,
            leap: None,
        }
    }

    /// The mount stands on something at `height`.
    pub(crate) fn stands_at(&mut self, height: f64) {
        self.footing = height;
    }

    /// The mount dashes in `tick` with a jump that was charged to `amount`, of 1.
    pub(crate) fn leap(&mut self, mount: &Mount, tick: u64, amount: f64) {
        self.leap = Some(Leap {
            until: tick + DASH_TICKS,
            left: mount.speed * DASH_FORWARD * DASH_REACH * amount,
            jump: mount.jump.max(mount.jump * DASH_UP * amount),
        });
    }

    /// Takes the move from `from` to `to`, whose end is on a floor or in a liquid when
    /// `supported`. A refused move takes nothing.
    pub(crate) fn take(
        &mut self,
        mount: &Mount,
        tick: u64,
        [from, to]: [[f64; 3]; 2],
        supported: bool,
    ) -> Result<(), TooFar> {
        #[allow(clippy::cast_precision_loss, reason = "a few ticks")]
        let passed = tick.saturating_sub(self.tick) as f64;
        self.tick = tick;
        self.left = passed.mul_add(a_tick(mount), self.left).min(cap(mount));
        let [dx, dy, dz] = [0, 1, 2].map(|a| to[a] - from[a]);
        let flies = mount.flight.is_some();
        let climb = if flies { dy } else { 0.0 };
        let way = dx.hypot(dz).hypot(climb);
        let leap = self.leap.filter(|l| tick < l.until);
        let spare = leap.map_or(0.0, |l| l.left);
        if way > self.left + spare {
            return Err(TooFar::Fast);
        }
        if !flies
            && dy > 0.0
            && to[1] - self.footing > apex(leap.map_or(mount.jump, |l| l.jump)) + REACH
        {
            return Err(TooFar::High);
        }
        // What the walk does not cover is of the dash.
        let walked = way.min(self.left);
        self.left -= walked;
        self.leap = leap.map(|l| Leap {
            left: l.left - (way - walked),
            ..l
        });
        if supported {
            self.footing = to[1];
        }
        Ok(())
    }
}

fn a_tick(mount: &Mount) -> f64 {
    mount.flight.map_or(mount.speed * WALKS, |f| f * FLIES) + SLACK
}

fn cap(mount: &Mount) -> f64 {
    a_tick(mount).mul_add(BURST, IMPULSE)
}

/// How high a jump of `strength` goes.
fn apex(strength: f64) -> f64 {
    let (mut velocity, mut height) = (strength, 0.0);
    while velocity > 0.0 {
        height += velocity;
        velocity = (velocity - 0.08) * 0.98;
    }
    height
}

#[cfg(test)]
mod tests;
