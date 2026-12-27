//! Going for whom it is angry at, as vanilla does: it runs after them and bites once a second what
//! it reaches. Who it is angry at, and for how long, is the kernel's.
//!
//! `ponytail:` it does not leap at its target, and it bites through a corner that hides its target.
//! Upgrade path: the leap, and a ray from its eyes.

use orewyn_shared::ai::goals::{Flag, Flags, Goal};

use super::{Body, Wanted};

/// The ticks between two bites.
const COOLDOWN: u32 = 20;
/// How far past its own box it reaches to the sides.
const REACH: f64 = 0.828_285_7;
/// The half width and the height of a player.
const PLAYER: [f64; 2] = [0.3, 1.8];
/// A player's eyes are this high.
const EYES: f64 = 1.62;

#[derive(Default)]
pub(super) struct Attack;

impl Goal<Body> for Attack {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        body.target.is_some()
    }

    fn can_continue(&mut self, body: &mut Body) -> bool {
        body.target.is_some()
    }

    fn start(&mut self, body: &mut Body) {
        body.attacking = true;
    }

    fn stop(&mut self, body: &mut Body) {
        body.attacking = false;
        body.wanted = Some(Wanted::Stay);
        body.look = None;
    }

    fn every_tick(&self) -> bool {
        true
    }

    fn tick(&mut self, body: &mut Body) {
        let Some(at) = body.target else {
            return;
        };
        body.look = Some([at[0], at[1] + EYES, at[2]]);
        body.wanted = Some(Wanted::Follow(at, 1.0));
    }
}

/// Whether a mob of the `size` whose feet are at `feet` reaches a player whose feet are at
/// `at`.
pub(super) fn reaches(feet: [f64; 3], size: [f32; 3], at: [f64; 3]) -> bool {
    let [width, height, _] = size.map(f64::from);
    let near = width / 2.0 + REACH + PLAYER[0];
    (at[0] - feet[0]).abs() < near
        && (at[2] - feet[2]).abs() < near
        && at[1] < feet[1] + height
        && feet[1] < at[1] + PLAYER[1]
}

/// The wait for the next bite of an attacker.
#[derive(Default)]
pub(super) struct Jaws {
    wait: u32,
}

impl Jaws {
    /// Whether a mob of the `size` bites in this tick.
    pub(super) fn tick(&mut self, body: &Body, size: [f32; 3]) -> bool {
        self.wait = self.wait.saturating_sub(1);
        let Some(at) = body.target.filter(|_| body.attacking && self.wait == 0) else {
            return false;
        };
        let reaches = reaches(body.feet, size, at);
        if reaches {
            self.wait = COOLDOWN;
        }
        reaches
    }
}
