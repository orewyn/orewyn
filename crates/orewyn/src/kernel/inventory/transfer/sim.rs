//! Items in the simulation, which has chunks and no players or entities.

use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;

use super::{Store, hopper};
use crate::kernel::blocks::write::{Changed, Editor};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::inventory::container::Kind;
use crate::model::item::{ContainerData, ItemData};

struct Simulated<'a> {
    chunks: &'a mut WorldChunks,
    changed: &'a mut Changed,
}

impl Store for Simulated<'_> {
    fn chunks(&mut self) -> Option<&mut WorldChunks> {
        Some(self.chunks)
    }

    fn items(&self) -> Arc<ItemData> {
        self.chunks.live.items.clone().unwrap_or_default()
    }

    fn read(&mut self, pos: Pos) -> ContainerData {
        let items = self.items();
        match (&items.format, self.chunks.block_entity(pos)) {
            (Some(format), Some(nbt)) => format.read(&items.table, nbt),
            _ => ContainerData::default(),
        }
    }

    fn write(&mut self, pos: Pos, kind: Kind, data: &ContainerData) {
        let items = self.items();
        let (Some(format), Some((entity, _))) = (&items.format, kind.entity()) else {
            return;
        };
        let old = self.chunks.block_entity(pos).unwrap_or_default().to_vec();
        self.chunks
            .set_block_entity(pos, format.write(&old, entity, data));
        Editor::new(self.chunks, self.changed).tell_comparators(pos);
    }
}

/// Fills the container at `pos`, as the set-up of a recorded case does.
pub(crate) fn fill(
    chunks: &mut WorldChunks,
    changed: &mut Changed,
    pos: Pos,
    data: &ContainerData,
) {
    let mut store = Simulated { chunks, changed };
    if let Some((kind, _)) = store.container(pos) {
        store.write(pos, kind, data);
    }
}

/// What the container block at `pos` holds.
pub(crate) fn contents(chunks: &mut WorldChunks, changed: &mut Changed, pos: Pos) -> ContainerData {
    Simulated { chunks, changed }.read(pos)
}

/// Ticks every hopper.
pub(crate) fn tick(chunks: &mut WorldChunks, changed: &mut Changed) {
    let all = chunks.live.hoppers.in_order();
    let mut store = Simulated { chunks, changed };
    for pos in all {
        hopper::tick(&mut store, pos);
    }
}
