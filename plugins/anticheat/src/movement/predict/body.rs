//! A player from one tick to the next: where it is, and the speeds that its
//! last move leaves it.

use super::around::Around;
use super::attempt::{Attempt, Through, fall};
use super::run;
use super::{Claim, GRAVITY, Span};

/// A player as the prediction knows it at the start of a tick.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent facts about a body"
)]
pub struct Motion {
    /// The feet.
    pub pos: [f64; 3],
    /// The yaw and pitch.
    pub rot: [f32; 2],
    /// The last move.
    pub moved: [f64; 3],
    /// The speed if nothing stopped the last move.
    pub speed: [f64; 3],
    /// The speed sideways that the player may have: x and z.
    pub run: [Span; 2],
    /// The speed up or down that the player may have.
    pub rise: Span,
    /// The speed of the fall that the last move ended.
    pub fell: f64,
    /// What the last tick left of the speed sideways.
    pub drag: f64,
    /// The last move ended on the ground.
    pub stood: bool,
    /// The player may stand on the ground.
    pub may_stand: bool,
    /// The ground has to be looked up: the last move does not tell.
    pub ask: bool,
    /// The last move was a sprint.
    pub sprinted: bool,
    /// Something held the player back in the last tick.
    pub slowed: bool,
    /// The client says that it pushed against a wall.
    pub wall: bool,
}

impl Motion {
    /// A player who stands still, somewhere.
    #[must_use]
    pub fn at(pos: [f64; 3], rot: [f32; 2]) -> Self {
        Self {
            pos,
            rot,
            ask: true,
            ..Self::default()
        }
    }

    /// The player after a move that nobody judges, such as a flight that the
    /// host allows: it may keep any part of that speed.
    #[must_use]
    pub fn follow(&self, claim: &Claim) -> Self {
        let d = [0, 1, 2].map(|i| claim.pos[i] - self.pos[i]);
        let kept = |v: f64| Span::of(v).with(0.0);
        Self {
            moved: d,
            speed: d,
            run: [kept(d[0]), kept(d[2])],
            rise: kept(d[1]).hull(kept(d[1]).map(fall)),
            ask: true,
            wall: claim.wall,
            ..Self::at(claim.pos, claim.rot)
        }
    }

    /// The player after a move that nothing stopped.
    pub(super) fn after(
        &self,
        claim: &Claim,
        around: &Around,
        attempt: &Attempt,
        aside: &run::Reach,
    ) -> Self {
        let d = [0, 1, 2].map(|i| claim.pos[i] - self.pos[i]);
        let drag = run::drag(self, around, attempt.through);
        let keep = |v: f64| Span::of(v * drag).with(0.0);
        let rise = match attempt.through {
            Through::Air => Span::of(fall(d[1])),
            // Lava leaves half of the speed and pulls down, water leaves 0.8.
            Through::Fluid => Span::of(fall(d[1]))
                .with(d[1] * 0.5 - 0.02)
                .with(d[1] * 0.8 - 0.005)
                .with(d[1] * 0.8),
            Through::Glide => Span::of(d[1]),
        };
        let slowed = around.slows;
        Self {
            pos: claim.pos,
            rot: claim.rot,
            moved: d,
            speed: [d[0] * drag, rise.hi, d[2] * drag],
            run: [keep(d[0]), keep(d[2])],
            rise: if slowed { rise.with(fall(0.0)) } else { rise },
            fell: 0.0,
            drag,
            stood: false,
            may_stand: false,
            ask: false,
            sprinted: aside.sprint,
            slowed,
            wall: claim.wall,
        }
    }

    /// The ground, a step or a ceiling stopped the move.
    pub(super) fn stop(&mut self, attempt: &Attempt, landed: bool) {
        // A fluid pulls down less than the air, or not at all.
        let still = match attempt.through {
            Through::Air => fall(0.0),
            Through::Fluid | Through::Glide => 0.0,
        };
        let exact = attempt.rise.hi - attempt.rise.lo < 1e-9 && attempt.through != Through::Fluid;
        self.rise = if exact {
            Span::of(still)
        } else {
            self.rise.with(still)
        };
        self.speed[1] = still;
        if landed {
            self.stood = true;
            self.may_stand = true;
            self.fell = -attempt.rise.lo;
            // Who only stands does not bounce.
            if self.fell <= GRAVITY {
                self.fell = 0.0;
            }
        }
    }
}
