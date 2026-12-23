//! One move against the prediction: every attempt goes through the blocks,
//! and the one that comes closest tells what the player did.

use alloc::vec::Vec;

use super::around::Around;
use super::attempt::{Attempt, Through, attempts};
use super::body::Motion;
use super::run::{self, reach};
use super::{Claim, EPSILON, Push, Space, Span, glide};

/// The heights of a player: standing, sneaking, and swimming or gliding.
const HEIGHTS: [f32; 3] = [1.8, 1.5, 0.6];
/// The most that a player moves in one tick, by any rule: a long fall is 3.92
/// blocks a tick, and a dive with an elytra less than that again.
const FARTHEST: f64 = 10.0;
/// The reach of a hand against a wall, to find out whether one is there.
const TOUCH: f64 = 0.01;
/// How far a glide may be from the prediction: its steering is computed in
/// the client from tables.
const GLIDE_SLACK: f64 = 0.01;

/// How one move fits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// How far it goes past the prediction sideways.
    pub aside: f64,
    /// How far it goes past the prediction up or down.
    pub height: f64,
    /// The player after it.
    pub next: Motion,
}

impl Fit {
    /// How far the move goes past the prediction, both ways together.
    #[must_use]
    pub fn miss(&self) -> f64 {
        super::length(self.aside, self.height)
    }

    /// The move is one that the vanilla client can make.
    #[must_use]
    pub fn fits(&self) -> bool {
        self.miss() <= EPSILON
    }
}

impl Motion {
    /// Judges one move. `None` when the blocks are not known.
    pub fn step(&self, claim: &Claim, space: &mut impl Space) -> Option<Fit> {
        let around = Around::at(space, self.pos)?;
        let mut m = *self;
        m.run = m.run.map(|v| v.map(|v| v * around.speed));
        if around.bounce > 0.0 {
            m.rise = m.rise.with(m.fell * around.bounce);
        }
        // No rule moves a player that far, and the host does not collide a
        // box over any distance.
        let far = (0..3).any(|i| (claim.pos[i] - self.pos[i]).abs() > FARTHEST);
        if around.unknown || far {
            return Some(Fit {
                aside: if far { FARTHEST } else { 0.0 },
                height: 0.0,
                next: self.follow(claim),
            });
        }
        let hop = m.look_up(&around, space)?;
        let tries = attempts(&m, &around, claim, hop);
        let mut best = m.fit_any(claim, &around, &tries, space)?;
        if !best.fits() && space.gliding() {
            // A tick of a glide can look like one of a fall. Its speed then
            // is the move itself: a glide has its drag behind it.
            for speed in [m.speed, m.moved] {
                m.speed = speed;
                let glide = Attempt {
                    rise: Span::of(glide::glide(speed, claim.rot)[1] + GLIDE_SLACK),
                    floor: false,
                    through: Through::Glide,
                    jump: false,
                };
                let glided = m.fit_any(claim, &around, &[glide], space)?;
                if glided.miss() < best.miss() {
                    best = glided;
                }
            }
        }
        if !best.fits() && m.stood && m.bumped_its_head(space)? {
            m.run = m.run.map(|v| v.map(|v| v / m.drag * run::AIR_DRAG));
            best = m.fit_any(claim, &around, &tries, space)?;
        }
        Some(best)
    }

    /// Whether the player may have jumped against a ceiling right above it
    /// two moves ago. That looks like standing, but the move after it was one
    /// in the air, with the drag of the air.
    fn bumped_its_head(&self, space: &mut impl Space) -> Option<bool> {
        let [x, y, z] = self.pos;
        let up = |height: f32| Push {
            feet: [x - 2.0 * self.moved[0], y, z - 2.0 * self.moved[2]],
            motion: [0.0, TOUCH, 0.0],
            height,
            on_ground: false,
        };
        let found = space.collide(&[up(HEIGHTS[0]), up(HEIGHTS[1])])?;
        Some(found.iter().any(|r| r[1] < TOUCH / 2.0))
    }

    /// The attempt that comes closest, in the pose that comes closest.
    fn fit_any(
        &self,
        claim: &Claim,
        around: &Around,
        tries: &[Attempt],
        space: &mut impl Space,
    ) -> Option<Fit> {
        let mut best: Option<Fit> = None;
        for height in HEIGHTS {
            for attempt in tries {
                let fit = self.fit(claim, around, attempt, height, space)?;
                if best.is_none_or(|b| fit.miss() < b.miss()) {
                    best = Some(fit);
                }
                if fit.fits() {
                    return best;
                }
            }
            if claim.pos[1] <= self.pos[1] {
                // Only a head that hits something tells the poses apart.
                break;
            }
        }
        best
    }

    /// Looks up what the last move does not tell: whether the player stands,
    /// and whether it is against a wall that it can hop over out of a fluid.
    fn look_up(&mut self, around: &Around, space: &mut impl Space) -> Option<bool> {
        let hop = self.wall && around.fluid();
        if !self.ask && !hop {
            return Some(false);
        }
        let near = |motion: [f64; 3]| Push {
            feet: self.pos,
            motion,
            height: HEIGHTS[2],
            on_ground: false,
        };
        let pushes = [
            near([0.0, -TOUCH, 0.0]),
            near([TOUCH, 0.0, 0.0]),
            near([-TOUCH, 0.0, 0.0]),
            near([0.0, 0.0, TOUCH]),
            near([0.0, 0.0, -TOUCH]),
        ];
        // The walls matter only for a hop.
        let asked = if hop { &pushes[..] } else { &pushes[..1] };
        let found = space.collide(asked)?;
        let stopped = |i: usize| {
            found
                .get(i)
                .zip(pushes.get(i))
                .is_some_and(|(r, p)| (0..3).any(|a| (r[a] - p.motion[a]).abs() > TOUCH / 2.0))
        };
        if self.ask {
            self.may_stand |= stopped(0);
        }
        Some(hop && (1..5).any(stopped))
    }

    fn fit(
        &self,
        claim: &Claim,
        around: &Around,
        attempt: &Attempt,
        height: f32,
        space: &mut impl Space,
    ) -> Option<Fit> {
        let d = [0, 1, 2].map(|i| claim.pos[i] - self.pos[i]);
        let push = |y: f64| Push {
            feet: self.pos,
            motion: [d[0], y, d[2]],
            height,
            on_ground: self.may_stand,
        };
        let mut pushes = Vec::with_capacity(2);
        pushes.push(push(attempt.rise.lo));
        if attempt.rise.hi > attempt.rise.lo {
            pushes.push(push(attempt.rise.hi));
        }
        let got = space.collide(&pushes)?;
        let (low, high) = (got.first()?[1], got.last()?[1]);
        let allowed = Span {
            lo: if attempt.floor {
                low.min(high)
            } else {
                f64::MIN
            },
            hi: high.max(low),
        };
        let landed = attempt.rise.lo < 0.0 && low - attempt.rise.lo > 1e-6 && d[1] <= low + EPSILON
            || attempt.rise.hi < 0.0 && high - attempt.rise.hi > 1e-6;
        // A step up ends a jump as a ceiling does.
        let bumped = attempt.rise.hi >= 0.0
            && (attempt.rise.hi - high).abs() > 1e-6
            && d[1] >= high - EPSILON;
        let aside = if attempt.through == Through::Glide {
            self.glide_miss(claim, d)
        } else {
            reach(self, self.run, around, attempt, claim)
        };
        let mut fit = Fit {
            aside: aside.miss,
            height: allowed.miss(d[1]),
            next: *self,
        };
        fit.next = self.after(claim, around, attempt, &aside);
        if fit.height <= EPSILON && (landed || bumped) {
            fit.next.stop(attempt, landed);
        }
        // A client that does not move sends nothing, also not that it came
        // to stand meanwhile.
        fit.next.ask =
            !landed && (!fit.fits() || d[1].abs() <= EPSILON || attempt.through == Through::Fluid);
        Some(fit)
    }

    fn glide_miss(&self, claim: &Claim, d: [f64; 3]) -> run::Reach {
        let to = glide::glide(self.speed, claim.rot);
        let wanted = [to[0], to[2]].map(|v| {
            let v = Span::of(v).with(0.0);
            Span {
                lo: v.lo - GLIDE_SLACK,
                hi: v.hi + GLIDE_SLACK,
            }
        });
        run::Reach {
            miss: super::length(wanted[0].miss(d[0]), wanted[1].miss(d[2])),
            sprint: false,
        }
    }
}
