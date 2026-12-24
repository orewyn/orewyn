//! The comparator signals of containers, and the output that a comparator stores.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::container::{Kind, resolve};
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
    /// `ponytail:` a furnace that burns answers with what it held when its contents were last
    /// written. Upgrade path: read the active furnaces with the hoppers of milestone 0.4.1.
    pub(crate) fn container_signal(&self, pos: Pos) -> Option<u8> {
        // A large chest answers for both halves at once.
        // ponytail: a chest under a solid block still answers. Upgrade path: vanilla's blocked
        // test with the chest screens.
        let (kind, halves) = resolve(self.registry()?, |at| self.state(at), pos)?;
        let (_, size) = kind.entity()?;
        let data = self.live.items.as_ref()?;
        let Some(format) = &data.format else {
            return Some(0);
        };
        if kind == Kind::Crafter {
            return Some(self.crafter_signal(pos));
        }
        let items: Vec<_> = halves
            .iter()
            .filter_map(|&at| self.block_entity(at))
            .flat_map(|nbt| format.read(&data.table, nbt).items)
            .collect();
        if items.is_empty() {
            return Some(0);
        }
        let size = usize::from(size) * halves.len();
        let fill: f32 = items
            .iter()
            .map(|(_, s)| f32::from(s.count) / f32::from(s.kind.max_stack.max(1)))
            .sum();
        #[allow(clippy::cast_precision_loss, reason = "at most 54 slots")]
        let level = (fill / size as f32 * 14.0).floor();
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
