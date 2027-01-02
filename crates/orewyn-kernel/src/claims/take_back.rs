//! What a call was lent comes back.

use orewyn_shared::world::ChunkPos;

use super::level::Stock;
use crate::kernel::item_flow::Cause;
use crate::kernel::tick::State;

impl State {
    /// Takes back what was lent beside the chunks, and does what follows the writes of
    /// containers: viewers see them, minecarts and chest boats that wait for loot get it, furnaces, brewing stands, campfires and jukeboxes go on
    /// with them, and composters take their items.
    pub(super) fn take_back(&mut self, stock: Stock) {
        self.inventories.furnaces = stock.furnaces;
        self.inventories.stands = stock.stands;
        self.take_back_wild(stock.wild);
        self.inventories.campfires = stock.campfires;
        for pos in stock.discs {
            self.play_disc(&stock.world, pos);
        }
        for (pos, stack) in stock.fed {
            self.compost(&stock.world, pos, stack);
        }
        for pos in stock.written {
            let chunk = ChunkPos::of_block(pos[0], pos[2]);
            self.blocks.stored.insert((stock.world.clone(), chunk));
            self.block_flow(&stock.world, pos, None, Cause::Plugin);
            self.block_entity_written(&stock.world, pos);
        }
        for held in stock.vehicles_written {
            self.show_vehicle_viewers(&stock.world, held, None);
            self.vehicle_flow(&stock.world, held, Cause::Plugin);
        }
        for held in stock.vehicles_read {
            self.unpack_vehicle_loot(&stock.world, held, None);
        }
    }
}
