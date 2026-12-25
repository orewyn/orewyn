//! What a redstone signal does to a structure block, as vanilla's `StructureBlock`: a
//! signal that arrives presses the button of the block's mode, once.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::tick::State;
use crate::model::{StructureMode, StructureSettings};

impl State {
    /// Takes what the structure blocks heard of their neighbours in this tick.
    pub(crate) fn tick_structure_signals(&mut self) {
        let waiting: Vec<(String, Vec<(Pos, bool)>)> = self
            .chunks
            .iter_mut()
            .map(|(name, c)| (name.clone(), std::mem::take(&mut c.live.signalled)))
            .filter(|(_, signals)| !signals.is_empty())
            .collect();
        for (world, signals) in waiting {
            for (pos, powered) in signals {
                self.signal_structure_block(&world, pos, powered);
            }
        }
    }

    fn signal_structure_block(&mut self, world: &str, pos: Pos, powered: bool) {
        let Some(format) = self.container_format(world) else {
            return;
        };
        let Some(nbt) = self.chunks.get(world).and_then(|c| c.block_entity(pos)) else {
            return;
        };
        let mut settings = format.read_structure_block(nbt);
        if settings.powered == powered {
            return;
        }
        settings.powered = powered;
        self.write_block_entities(world, vec![(pos, format.structure_block(&settings))]);
        if powered && !settings.name.is_empty() {
            self.trigger_structure_block(world, pos, &settings);
        }
    }

    fn trigger_structure_block(&mut self, world: &str, pos: Pos, settings: &StructureSettings) {
        let Some(store) = self.player_settings.tests.clone() else {
            return;
        };
        match settings.mode {
            // Vanilla saves to memory here, not to a file.
            StructureMode::Save => {
                if let Some(structure) = self.saved_box(world, pos, settings) {
                    store.keep(&settings.name, structure);
                }
            }
            // Whatever size the block shows, unlike its button.
            StructureMode::Load => {
                if let Some(structure) = store.structure(&settings.name) {
                    let sized = StructureSettings {
                        size: structure.size,
                        ..settings.clone()
                    };
                    self.write_structure_block(world, pos, &sized);
                    self.place_loaded(world, pos, &sized, &structure);
                }
            }
            StructureMode::Corner => store.forget(&settings.name),
            StructureMode::Data => {}
        }
    }
}
