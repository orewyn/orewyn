//! Writes the blocks that waited for storage or the generator.

use crate::kernel::chunks::WorldChunks;
use crate::kernel::chunks::Write;
use crate::kernel::store::EntityId;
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
    /// Remembers the selected slot when a use-on-block action was queued.
    pub(crate) fn queued_hand(&mut self, player: EntityId, seq: u64, action: &ClientAction) {
        // A slot that waits for plugins is the one that is selected when the action applies.
        if self.actions.slot_waits(player) {
            return;
        }
        if uses_item(action)
            || matches!(
                action,
                ClientAction::SwapHands | ClientAction::UseEntity { .. }
            )
        {
            let selected = self.inventory(player).selected;
            self.blocks.held.insert(seq, selected);
        }
    }

    /// The slot that [`Self::queued_hand`] noted for the action `seq`.
    pub(crate) fn peek_queued_slot(&self, seq: u64) -> Option<u8> {
        self.blocks.held.get(&seq).copied()
    }

    /// The hotbar slot that was selected when the queued action `seq` was done.
    pub(crate) fn take_queued_slot(&mut self, seq: u64) -> Option<u8> {
        self.blocks.held.remove(&seq)
    }

    /// Loads the chunks that writes of a world wait for and applies the writes that waited for it, for a
    /// save that cannot wait for later ticks.
    pub(crate) fn finish_loads(&mut self, world: &str) {
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.load_held(&self.pool);
        }
        self.write_held();
    }

    /// Applies the writes whose chunks are ready since they were asked for.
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
                    Write::Block(pos, state, flags) => {
                        self.write_flagged(&world, &[(pos, state)], flags);
                    }
                    Write::Biome(pos, biome) => {
                        self.write_biomes(&world, &[(pos, biome)]);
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
