//! How far the client of the rider who steers may move a mount, by what its plugin says of it
//! ([ADR-0736](../../../../../docs/adr/ADR-0736-the-provider-of-mobs-says-how-they-are-ridden.md)).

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

/// What one mount may still do.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reins {
    /// The tick of the last move.
    tick: u64,
    /// The blocks that it may move now.
    left: f64,
    /// The height that it last stood or swam at.
    footing: f64,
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
        }
    }

    /// The mount stands on something at `height`.
    pub(crate) fn stands_at(&mut self, height: f64) {
        self.footing = height;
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
        if way > self.left {
            return Err(TooFar::Fast);
        }
        if !flies && dy > 0.0 && to[1] - self.footing > apex(mount.jump) + REACH {
            return Err(TooFar::High);
        }
        self.left -= way;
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
