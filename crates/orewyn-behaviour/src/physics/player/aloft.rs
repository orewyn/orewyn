//! The bodies that go through the air in their own way ([`Aloft`]).

use orewyn_shared::world::physics::Aloft;

use super::Step;
use super::math::{add, times};

impl Step<'_> {
    /// `aiStep` of the Wither, before it moves.
    pub(super) fn damp(&mut self) {
        if self.body.aloft == Aloft::Damps {
            self.body.velocity.y *= 0.6;
        }
    }

    /// Moves a body that the air and the fluids of a player do not move, if it is one.
    pub(super) fn apart(&mut self, input: [f32; 2]) -> bool {
        if self.body.drifts {
            self.drift();
            return true;
        }
        match self.body.aloft {
            Aloft::Soars(speed) => self.soar(speed, input),
            // A ghost has its own tick.
            Aloft::Plain | Aloft::Damps | Aloft::Ghosts { .. } => return false,
        }
        self.body.fall = 0.0;
        true
    }

    /// `travelFlying` of 26.4.1.
    fn soar(&mut self, speed: f32, input: [f32; 2]) {
        let drag = if self.wet.in_water() {
            f64::from(0.8_f32)
        } else if self.wet.in_liquid() {
            0.5
        } else {
            f64::from(0.91_f32)
        };
        self.push(speed, input);
        self.shift(self.body.velocity.into());
        self.body.velocity = <[f64; 3]>::from(self.body.velocity)
            .map(|v| v * drag)
            .into();
    }

    /// The tick of a body with no physics, as the vex and as `aiStep` of the ender dragon.
    pub(super) fn ghost(&mut self, speed: f32, drag: [f64; 3], input: [f32; 2]) {
        self.push(speed, input);
        self.body.pos = add(self.body.pos.into(), self.body.velocity.into()).into();
        self.body.velocity = times(self.body.velocity.into(), drag).into();
        (self.body.on_ground, self.body.wall) = (false, false);
        self.body.support = None;
        self.body.fall = 0.0;
    }
}
