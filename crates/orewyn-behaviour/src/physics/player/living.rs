//! The tick of a living entity that is no player, and how one starts
//! ([ADR-0274](../../../../../docs/adr/ADR-0274-living-entities-on-physics.md)).

use orewyn_shared::world::physics::{Aloft, BlockReader, Drive, Mover, Swim};

use super::Step;
use super::effects::Cold;
use super::fluids::Wet;
use crate::vanilla::physics::VanillaPhysics;

impl Step<'_> {
    /// The move of a swimmer in water, after what its move control adds upwards.
    pub(super) fn swim(&mut self, swim: Swim, input: [f32; 2]) {
        self.body.velocity.y += f64::from(self.body.flight.unwrap_or(0.0));
        let push = swim.push.unwrap_or_else(|| self.speed());
        self.push(push, input);
        self.shift(self.body.velocity.into());
        self.body.velocity = <[f64; 3]>::from(self.body.velocity).map(|v| v * 0.9).into();
        if swim.sinks {
            self.body.velocity.y -= 0.005;
        }
        self.body.fall = 0.0;
    }

    /// One tick of a squid: it only moves, and out of water gravity pulls it straight down.
    pub(super) fn drift(&mut self) {
        if !self.wet.in_water() {
            let y = self.body.velocity.y;
            self.body.velocity = [0.0, (y - self.gravity(y)) * f64::from(0.98_f32), 0.0].into();
        }
        self.shift(self.body.velocity.into());
    }

    /// One tick of a living entity that is no player: it has no keys to sneak, sprint or swim
    /// with, and keeps its pose.
    fn live(&mut self, drive: Drive) {
        self.body.drive = Some(drive);
        self.body.keys.jump = drive.jump;
        self.body.flight = drive.flight;
        self.body.in_powder_snow = false;
        if let Aloft::Ghosts {
            speed,
            drag,
            drag_y,
        } = self.body.aloft
        {
            return self.ghost(speed, [drag, drag_y, drag], [drive.side, drive.ahead]);
        }
        self.soak();
        self.damp();
        self.advance(self.body.keys);
        // As `Spider.tick` of 26.4.1: the wall that this move met is climbed from the next.
        self.body.clings = self.body.clings.map(|_| self.body.wall);
        self.float();
        self.freeze();
    }

    /// Whether it moves as in a fluid. To a strider lava is a floor, so it moves as on land.
    pub(super) fn in_fluid(&self) -> bool {
        self.wet.in_water() || self.wet.in_liquid() && !self.body.strides
    }

    /// Keeps a strider on the surface of lava: in the lava it rises, until it stands in the
    /// middle of the top block, as `floatStrider` of 26.4.1.
    fn float(&mut self) {
        if !self.body.strides || !self.wet.lava_deeper_than(0.0) {
            return;
        }
        let [x, y, z] = self.feet();
        let surfaced = self.body.pos.y > f64::from(y) + 0.5 - f64::from(1.0e-5_f32)
            && !self.physics.is_lava_at(self.blocks, [x, y + 1, z]);
        if surfaced {
            self.body.on_ground = true;
        } else {
            let [vx, vy, vz]: [f64; 3] = self.body.velocity.into();
            self.body.velocity = [vx * 0.5, vy * 0.5 + 0.05, vz * 0.5].into();
        }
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

    pub(in crate::physics) fn living_tick(
        &self,
        blocks: &dyn BlockReader,
        body: &mut Mover,
        drive: Drive,
    ) {
        self.step(blocks, body).live(drive);
    }
}
