//! The comparator signals of containers, and the output that a comparator stores.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::container::{Kind, resolve};
use crate::kernel::blocks::COMMAND_BLOCKS;
use crate::kernel::chunks::WorldChunks;
use crate::model::item::ItemStack;
use orewyn_shared::world::behaviour::DETECTOR;

/// The signal of `size` slots that hold `stacks`: 0 for none, else 1 to 15 by how full they
/// are.
pub(crate) fn fill_signal<'a>(stacks: impl Iterator<Item = &'a ItemStack>, size: usize) -> u8 {
    let mut any = false;
    let fill: f32 = stacks
        .map(|s| {
            any = true;
            f32::from(s.count) / f32::from(s.kind.max_stack.max(1))
        })
        .sum();
    if !any {
        return 0;
    }
    #[allow(clippy::cast_precision_loss, reason = "at most 54 slots")]
    let level = (fill / size as f32 * 14.0).floor();
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "between 0 and 14"
    )]
    let level = level.clamp(0.0, 14.0) as u8;
    level + 1
}

impl WorldChunks {
    /// Whether a block of the state holds items that comparators count.
    pub(crate) fn holds_items(&self, state: u32) -> bool {
        let name = self.registry().and_then(|r| r.block_name(state));
        name.and_then(Kind::of).and_then(Kind::entity).is_some()
    }

    /// The signal of the container at `pos`: 0 when empty, else 1 to 15 by how full its slots are.
    /// `None` for a block that holds no items.
    ///
    /// `ponytail:` a furnace that burns answers with what it held when its contents were last
    /// written. Upgrade path: read the active furnaces with the hoppers of milestone 0.4.1.
    pub(crate) fn container_signal(&self, pos: Pos) -> Option<u8> {
        if let Some(signal) = self.cart_signal(pos) {
            return Some(signal);
        }
        if let Some(signal) = self.command_signal(pos) {
            return Some(signal);
        }
        // A large chest answers for both halves at once.
        let (kind, halves) = resolve(self.registry()?, |at| self.state(at), pos)?;
        let (_, size) = kind.entity()?;
        let sat_on = |[x, y, z]: Pos| self.live.cat_seats.contains(&[x, y + 1, z]);
        if kind.is_chest() && halves.iter().any(|&at| self.roofed(at) || sat_on(at)) {
            return Some(0);
        }
        let data = self.live.items.as_ref()?;
        let Some(format) = &data.format else {
            return Some(0);
        };
        if kind == Kind::Jukebox {
            let nbt = self.block_entity(pos).unwrap_or_default();
            let items = format.read(&data.table, nbt).items;
            let song = items.first().and_then(|(_, s)| s.kind.song);
            return Some(song.map_or(0, |song| song.output));
        }
        if kind == Kind::Lectern {
            let nbt = self.block_entity(pos).unwrap_or_default();
            return Some(super::lectern::signal(
                &format.read(&data.table, nbt),
                &**format,
            ));
        }
        if kind == Kind::Bookshelf {
            let nbt = self.block_entity(pos);
            return Some(nbt.map_or(0, |nbt| format.last_slot(nbt)));
        }
        if kind == Kind::Shelf {
            return Some(self.block_entity(pos).map_or(0, |nbt| {
                let items = format.read(&data.table, nbt).items;
                items.iter().fold(0, |bits, (slot, _)| bits | 1 << slot)
            }));
        }
        if kind == Kind::Crafter {
            return Some(self.crafter_signal(pos));
        }
        let items: Vec<_> = halves
            .iter()
            .filter_map(|&at| self.block_entity(at))
            .flat_map(|nbt| format.read(&data.table, nbt).items)
            .collect();
        Some(fill_signal(
            items.iter().map(|(_, s)| s),
            usize::from(size) * halves.len(),
        ))
    }

    /// Whether the block over `pos` holds a lid below it shut.
    pub(crate) fn roofed(&self, [x, y, z]: Pos) -> bool {
        let above = self.state([x, y + 1, z]);
        above.is_some_and(|s| self.traits(s).is_some_and(|t| t.conductor))
    }

    /// The signal of the command block at `pos`.
    fn command_signal(&self, pos: Pos) -> Option<u8> {
        let name = self.registry()?.block_name(self.state(pos)?)?;
        if !COMMAND_BLOCKS.contains(&name) {
            return None;
        }
        let format = self.live.items.as_ref()?.format.as_ref()?;
        Some(
            self.block_entity(pos)
                .map_or(0, |n| format.success_count(n)),
        )
    }

    /// The signal of the cart with slots or a command on the detector rail at `pos`.
    fn cart_signal(&self, pos: Pos) -> Option<u8> {
        let state = self.state(pos)?;
        let registry = self.registry()?;
        if registry.block_name(state)? != "minecraft:detector_rail"
            || !registry
                .state(state)?
                .pairs()
                .any(|p| p == ("powered", "true"))
        {
            return None;
        }
        let there = self.live.touching.get(&pos)?;
        let mut on = there.iter().filter(|t| t.reaches(pos, DETECTOR));
        on.find_map(|t| t.signal)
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
