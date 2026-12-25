//! The load button: places a saved structure, or first shows its size.

use orewyn_shared::world::behaviour::Pos;

use super::Stamp;
use crate::kernel::tick::State;
use crate::model::{StructureMode, StructureSettings};

impl State {
    /// Loads for the block at `pos`; the message key of how it went. A structure of another
    /// size than the block shows is not placed yet: the block takes its size, as vanilla's
    /// `placeStructureIfSameSize` does.
    pub(super) fn load_structure(
        &mut self,
        world: &str,
        pos: Pos,
        settings: &StructureSettings,
    ) -> &'static str {
        let store = self.player_settings.tests.as_ref();
        let found = store.and_then(|t| t.structure(&settings.name));
        let Some(structure) = found.filter(|_| settings.mode == StructureMode::Load) else {
            return "structure_block.load_not_found";
        };
        if structure.size != settings.size {
            let sized = StructureSettings {
                size: structure.size,
                ..settings.clone()
            };
            self.write_structure_block(world, pos, &sized);
            return "structure_block.load_prepare";
        }
        let origin = [0, 1, 2].map(|i| pos[i] + settings.offset[i]);
        let how = Stamp {
            mirror: settings.mirror,
            rotation: settings.rotation,
            integrity: settings.integrity,
            // Vanilla takes the clock for a seed of 0.
            seed: match settings.seed {
                0 => self.tick.cast_signed(),
                seed => seed,
            },
            strict: settings.strict,
        };
        self.stamp_structure(world, origin, &structure, &how);
        "structure_block.load_success"
    }
}
