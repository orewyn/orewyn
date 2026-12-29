//! What status effects do to a move: the walking speed, the jump, gravity and drag.

use super::Step;
use super::travel::GRAVITY;

/// The movement speed attribute of a player, and what sprinting multiplies it by.
const SPEED: f64 = 0.1_f32 as f64;
const SPRINT: f64 = 0.3_f32 as f64;

impl Step<'_> {
    /// The walking speed: the movement speed attribute, with freezing, the effects
    /// and sprint.
    pub(super) fn speed(&self) -> f32 {
        // ponytail: freezing does not change others, whose speed their AI sets.
        if let Some(drive) = self.body.drive {
            return self.with_effects(f64::from(drive.speed), 0.0);
        }
        let base = SPEED - f64::from(self.body.chill);
        let sprint = if self.body.sprinting { SPRINT } else { 0.0 };
        self.with_effects(base, sprint)
    }

    /// A walking speed with speed, slowness and `sprint` on it.
    #[expect(clippy::cast_possible_truncation, reason = "as Java casts")]
    fn with_effects(&self, base: f64, sprint: f64) -> f32 {
        let effects = self.body.effects;
        let speed = f64::from(0.2_f32) * f64::from(effects.speed);
        let slowness = f64::from(-0.15_f32) * f64::from(effects.slowness);
        let value = [speed, slowness, sprint]
            .into_iter()
            .fold(base, |value, amount| value * (1.0 + amount));
        value.clamp(0.0, 1024.0) as f32
    }

    /// What jump boost adds to the speed of a jump.
    pub(super) fn jump_boost(&self) -> f32 {
        0.1 * f32::from(self.body.effects.jump_boost)
    }

    /// The gravity of a body whose vertical speed is `rise`.
    pub(super) fn gravity(&self, rise: f64) -> f64 {
        let gravity = self.body.gravity.unwrap_or(GRAVITY);
        if self.body.no_gravity {
            0.0
        } else if rise <= 0.0 && self.body.effects.slow_falling {
            gravity.min(0.01)
        } else {
            gravity
        }
    }

    /// The vertical speed in the air after gravity, or what levitation makes of it.
    pub(super) fn pulled(&self, rise: f64) -> f64 {
        let levitation = self.body.effects.levitation;
        if levitation > 0 {
            rise + (0.05 * f64::from(levitation) - rise) * 0.2
        } else {
            rise - self.gravity(rise)
        }
    }

    /// Slow falling and levitation forget how far the body fell.
    pub(super) fn hover(&mut self) {
        if self.body.effects.slow_falling || self.body.effects.levitation > 0 {
            self.body.fall = 0.0;
        }
    }

    /// What water leaves of the horizontal speed.
    pub(super) fn water_drag(&self) -> f32 {
        if self.body.effects.dolphins_grace {
            0.96
        } else if self.body.sprinting {
            0.9
        } else {
            0.8
        }
    }

    /// What a cobweb leaves of the next move.
    pub(super) fn web_hold(&self) -> [f64; 3] {
        if self.body.effects.weaving {
            [0.5, 0.25, 0.5]
        } else {
            [0.25, f64::from(0.05_f32), 0.25]
        }
    }
}
