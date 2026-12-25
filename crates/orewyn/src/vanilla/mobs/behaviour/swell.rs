//! Swelling beside a player and exploding, as `SwellGoal` and `Creeper.tick` of 26.4.1: the
//! goal says whether the fuse runs, and the fuse counts.

use orewyn_shared::ai::goals::{Flag, Flags, Goal};
use orewyn_shared::world::mobs::{Fuse, MobSenses};

use super::{Body, Mind, Wanted};

/// The square of the blocks within which it starts to swell, and past which it stops.
const NEAR_SQ: f64 = 9.0;
const FAR_SQ: f64 = 49.0;
/// The ticks from the hiss to the explosion, `Creeper.maxSwell`.
const TICKS: u16 = 30;

/// It stands still while its target is near and in sight, or once it is lit.
#[derive(Default)]
pub(super) struct Swell;

impl Goal<Body> for Swell {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        let near = |at| body.distance_sq(at) < NEAR_SQ;
        body.ignited || body.swelling || body.target.is_some_and(near)
    }

    fn start(&mut self, body: &mut Body) {
        body.wanted = Some(Wanted::Stay);
    }

    fn every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, body: &mut Body) {
        let near = body.target.is_some_and(|at| body.distance_sq(at) <= FAR_SQ);
        body.swelling = near && body.sees_target;
    }
}

/// The fuse of one mob, from tick to tick.
#[derive(Debug, Default)]
pub(super) struct Charge {
    swell: u16,
    rises: bool,
}

impl Charge {
    /// One tick. It runs while the mob swells, or once `ignited` for good.
    pub(super) fn tick(&mut self, rises: bool) -> Option<Fuse> {
        let turned = rises != self.rises;
        self.rises = rises;
        self.swell = if rises {
            self.swell.saturating_add(1)
        } else {
            self.swell.saturating_sub(1)
        };
        if self.swell >= TICKS {
            self.swell = 0;
            return Some(Fuse::Explodes);
        }
        turned.then_some(if rises { Fuse::Swells } else { Fuse::Shrinks })
    }
}

impl Mind {
    /// Moves the fuse of one that explodes.
    pub(super) fn swell(&mut self, senses: &MobSenses<'_>) -> Option<Fuse> {
        let rises = senses.ignited || self.body.swelling;
        self.charge.as_mut()?.tick(rises)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fuse_hisses_once_and_explodes_after_a_second_and_a_half() {
        let mut charge = Charge::default();
        assert_eq!(charge.tick(true), Some(Fuse::Swells));
        for _ in 2..TICKS {
            assert_eq!(charge.tick(true), None);
        }
        assert_eq!(charge.tick(true), Some(Fuse::Explodes));
    }

    #[test]
    fn a_fuse_that_calms_down_has_to_run_down_again() {
        let mut charge = Charge::default();
        for _ in 0..20 {
            charge.tick(true);
        }
        assert_eq!(charge.tick(false), Some(Fuse::Shrinks));
        for _ in 0..5 {
            assert_eq!(charge.tick(false), None);
        }
        assert_eq!(charge.tick(true), Some(Fuse::Swells));
        for _ in 0..14 {
            assert_eq!(charge.tick(true), None);
        }
        assert_eq!(charge.tick(true), Some(Fuse::Explodes));
    }
}
