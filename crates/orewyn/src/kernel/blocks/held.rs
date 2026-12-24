//! Writes the blocks that waited for the generator.

use crate::kernel::chunks::WorldChunks;
use crate::kernel::chunks::Write;
use crate::kernel::tick::State;
use crate::model::ClientAction;

/// Whether the client may have used up an item on its own.
pub(crate) const fn uses_item(action: &ClientAction) -> bool {
    matches!(
        action,
        ClientAction::UseOnBlock(_) | ClientAction::UseItem(_)
    )
}

impl State {
    /// Applies the writes whose chunks the generator finished since they were asked for.
    pub(crate) fn write_held(&mut self) {
        let due: Vec<(String, Vec<Write>)> = self
            .chunks
            .iter_mut()
            .map(|(world, chunks)| (world.clone(), chunks.take_held()))
            .filter(|(_, writes)| !writes.is_empty())
            .collect();
        for (world, writes) in due {
            for write in writes {
                match write {
                    Write::Block(pos, state, updates) => {
                        self.write_blocks(&world, &[(pos, state)], updates);
                    }
                    Write::Entity(pos, nbt) => {
                        self.write_block_entities(&world, vec![(pos, nbt)]);
                    }
                }
            }
        }
    }
}

impl WorldChunks {
    /// The registry index of the block of a state.
    pub(crate) fn block_of(&self, state: u32) -> u32 {
        self.registry()
            .and_then(|r| r.state(state))
            .map_or(0, |s| s.block)
    }
}
