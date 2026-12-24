//! The tick of a living entity that is no player, and how one starts
//! ([ADR i0206](../../../../../../docs/adr/i0206-living-entities-on-physics.md)).

use orewyn_shared::world::physics::{BlockReader, Drive, Mover};

use super::Step;
use super::effects::Cold;
use super::fluids::Wet;
use crate::vanilla::physics::VanillaPhysics;

impl Step<'_> {
    /// One tick of a living entity that is no player: it has no keys to sneak,
    /// sprint or swim with, and keeps its pose.
    fn live(&mut self, drive: Drive) {
        self.body.drive = Some(drive);
        self.body.keys.jump = drive.jump;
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
