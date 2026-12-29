//! The bodies that go through the air in their own way ([`Aloft`]).

use orewyn_shared::world::physics::Aloft;

use super::Step;
use super::math::{add, times};

/// What a vex's move control adds to its speed in one tick.
const GHOST_SPEED: f32 = 0.05;

impl Step<'_> {
    /// `aiStep` of the Wither, before it moves.
    pub(super) fn damp(&mut self) {
        if self.body.aloft == Aloft::Damps {
            self.body.velocity[1] *= 0.6;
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
            Aloft::Ghosts => self.ghost(input),
            Aloft::Plain | Aloft::Damps => return false,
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
        self.shift(self.body.velocity);
        self.body.velocity = self.body.velocity.map(|v| v * drag);
    }

    /// The move of a vex, which has no physics: it goes on through whatever is there.
    fn ghost(&mut self, input: [f32; 2]) {
        self.push(GHOST_SPEED, input);
        self.body.pos = add(self.body.pos, self.body.velocity);
        (self.body.on_ground, self.body.wall) = (false, false);
        self.body.support = None;
        let drag = [0.91_f32, 0.98, 0.91].map(f64::from);
        self.body.velocity = times(self.body.velocity, drag);
    }
}
