//! The comparator signals of containers, and the output that a comparator stores.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::container::Kind;
use crate::kernel::chunks::WorldChunks;

impl WorldChunks {
    /// Whether a block of the state holds items that comparators count.
    pub(crate) fn holds_items(&self, state: u32) -> bool {
        let name = self.registry().and_then(|r| r.block_name(state));
        name.and_then(Kind::of).and_then(Kind::entity).is_some()
    }

    /// The signal of the container at `pos` (`getRedstoneSignalFromContainer`): 0 when empty,
    /// else 1 to 15 by how full its slots are. `None` for a block that holds no items.
    ///
    /// `ponytail:` one block of a double chest, and a furnace that burns answers with what it
    /// held when its contents were last written. Upgrade path: read both halves and the active
    /// furnaces with the hoppers of milestone 0.4.1.
    pub(crate) fn container_signal(&self, pos: Pos) -> Option<u8> {
        let name = self.registry()?.block_name(self.state(pos)?)?;
        let (_, size) = Kind::of(name)?.entity()?;
        let data = self.live.items.as_ref()?;
        let (Some(format), Some(nbt)) = (&data.format, self.block_entity(pos)) else {
            return Some(0);
        };
        let items = format.read(&data.table, nbt).items;
        if items.is_empty() {
            return Some(0);
        }
        let fill: f32 = items
            .iter()
            .map(|(_, s)| f32::from(s.count) / f32::from(s.kind.max_stack.max(1)))
            .sum();
        let level = (fill / f32::from(size) * 14.0).floor();
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "between 0 and 14"
        )]
        let level = level.clamp(0.0, 14.0) as u8;
        Some(level + 1)
    }

    pub(crate) fn comparator_output(&self, pos: Pos) -> u8 {
        let format = self.live.items.as_ref().and_then(|d| d.format.as_ref());
        match (format, self.block_entity(pos)) {
            (Some(format), Some(nbt)) => format.comparator_output(nbt),
            _ => 0,
        }
    }

    pub(crate) fn set_comparator_output(&mut self, pos: Pos, output: u8) {
        let Some(data) = self.live.items.clone() else {
            return;
        };
        let Some(format) = &data.format else {
            return;
        };
        let nbt = format.with_comparator_output(self.block_entity(pos).unwrap_or_default(), output);
        self.set_block_entity(pos, nbt);
    }
}
