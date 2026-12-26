//! The tick of a living entity that is no player, and how one starts
//! ([ADR-0274](../../../../../../docs/adr/ADR-0274-living-entities-on-physics.md)).

use orewyn_shared::world::physics::{BlockReader, Drive, Mover};

use super::Step;
use super::effects::Cold;
use super::fluids::Wet;
use crate::vanilla::physics::VanillaPhysics;

impl Step<'_> {
    /// `AbstractFish.travelInWater`, after what its move control adds upwards.
    pub(super) fn swim(&mut self, input: [f32; 2]) {
        self.body.velocity[1] += f64::from(self.body.flight.unwrap_or(0.0));
        self.push(0.01, input);
        self.shift(self.body.velocity);
        self.body.velocity = self.body.velocity.map(|v| v * 0.9);
        self.body.velocity[1] -= 0.005;
        self.body.fall = 0.0;
    }

    /// One tick of a living entity that is no player: it has no keys to sneak,
    /// sprint or swim with, and keeps its pose.
    /// `Squid.travel`: it only moves; out of water gravity pulls it straight down.
    pub(super) fn drift(&mut self) {
        if !self.wet.in_water() {
            let y = self.body.velocity[1];
            self.body.velocity = [0.0, (y - self.gravity(y)) * f64::from(0.98_f32), 0.0];
        }
        self.shift(self.body.velocity);
    }

    fn live(&mut self, drive: Drive) {
        self.body.drive = Some(drive);
        self.body.keys.jump = drive.jump;
        self.body.flight = drive.flight;
        self.body.in_powder_snow = false;
        self.soak();
        self.advance(self.body.keys);
        self.freeze();
    }
}

impl VanillaPhysics {
    pub(super) fn step<'a>(&'a self, blocks: &'a dyn BlockReader, body: &'a mut Mover) -> Step<'a> {
        Step {
            physics: self,
            blocks,
            body,
            wet: Wet::default(),
            moved: Vec::new(),
            cold: Cold::default(),
        }
    }

    pub(in crate::vanilla::physics) fn living_tick(
        &self,
        blocks: &dyn BlockReader,
        body: &mut Mover,
        drive: Drive,
    ) {
        self.step(blocks, body).live(drive);
    }
}
