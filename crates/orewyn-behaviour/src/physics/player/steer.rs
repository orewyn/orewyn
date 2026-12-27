//! What the held keys change before a body moves.

use orewyn_shared::world::physics::{Keys, Pose};

use super::{FLY_SPEED, Step};

impl Step<'_> {
    /// The sneaking and sprinting of the client, and what jump and sneak do
    /// beyond a jump.
    pub(super) fn steer(&mut self, keys: Keys, before: Keys) {
        self.sneak_and_sprint(keys, before);
        if keys.jump && !before.jump && !self.climbing() {
            let may = !self.body.flying && !self.body.on_ground && self.body.glider;
            self.body.gliding |= may && !self.wet.in_liquid();
        }
        if self.wet.in_water() && keys.sneak && !self.body.flying {
            self.body.velocity[1] -= f64::from(0.04_f32);
        }
        if self.body.flying && keys.jump != keys.sneak {
            let way: f32 = if keys.jump { 1.0 } else { -1.0 };
            self.body.velocity[1] += f64::from(way * FLY_SPEED * 3.0);
        }
    }

    fn sneak_and_sprint(&mut self, keys: Keys, before: Keys) {
        let swimming = self.body.swimming && !self.body.flying;
        self.body.crouching = !self.body.flying
            && !swimming
            && self.fits(Pose::Crouching)
            && (before.sneak || !self.fits(Pose::Standing));
        let ahead = keys.forward && !keys.back;
        let crawling = self.body.pose == Pose::Flat && !self.wet.in_water();
        let slow = (self.body.crouching || crawling) && !self.wet.eyes_in_water;
        if ahead && keys.sprint && !keys.use_item && !slow && !self.body.gliding {
            self.body.sprinting = true;
        }
        let swims = swimming && self.wet.in_water();
        let stopped = !swims && self.body.wall && !self.body.grazed;
        if !ahead || keys.use_item || stopped {
            self.body.sprinting = false;
        }
    }
}
