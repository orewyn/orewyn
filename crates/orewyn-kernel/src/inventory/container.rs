//! The blocks that hold items: how their block entities are read and written.

use std::sync::Arc;

use crate::model::item::{ContainerData, ItemStack};
use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{BlockView, Pos, Side};

use crate::kernel::blocks::write::Editor;
use crate::kernel::tick::State;

pub(crate) use super::kind::Kind;

/// The other half of a double chest, and whether `pos` is the first half.
fn partner(pos: Pos, properties: &[(Arc<str>, Arc<str>)]) -> Option<(Pos, bool)> {
    let get = |name: &str| properties.iter().find(|p| &*p.0 == name).map(|p| &*p.1);
    let right = match get("type")? {
        "right" => true,
        "left" => false,
        _ => return None,
    };
    let (clockwise, counter) = match get("facing")? {
        "north" => (Side::East, Side::West),
        "south" => (Side::West, Side::East),
        "west" => (Side::North, Side::South),
        "east" => (Side::South, Side::North),
        _ => return None,
    };
    let side = if right { counter } else { clockwise };
    Some((side.from(pos), right))
}

/// The kind of the block at `pos`, with the positions that its screen shows: both halves
/// of a double chest, the first half first. `state_at` reads the block state of a position.
pub(crate) fn resolve(
    registry: &BlockRegistry,
    state_at: impl Fn(Pos) -> Option<u32>,
    pos: Pos,
) -> Option<(Kind, Vec<Pos>)> {
    let state = state_at(pos)?;
    let name = registry.block_name(state)?;
    let kind = Kind::of(name)?;
    let properties = &registry.state(state)?.properties;
    let other = partner(pos, properties)
        .filter(|(at, _)| state_at(*at).is_some_and(|s| registry.block_name(s) == Some(name)));
    let at = match other {
        Some((other, true)) => vec![pos, other],
        Some((other, false)) => vec![other, pos],
        None => vec![pos],
    };
    Some((kind, at))
}

impl Editor<'_> {
    /// Tells the comparators that read the container at `pos` that its contents changed.
    pub(crate) fn tell_comparators(&mut self, pos: Pos) {
        // The comparators of both halves of a large chest hear of a change in either.
        let chunks = &*self.chunks;
        let halves = chunks
            .registry()
            .and_then(|r| resolve(r, |at| chunks.state(at), pos))
            .map_or_else(|| vec![pos], |(_, at)| at);
        for pos in halves {
            if let Some(state) = self.chunks.state(pos) {
                self.live_any(state, |live, level| live.output_changed(level, pos));
            }
        }
    }
}

impl State {
    /// The kind of the block at `pos`, with the positions that its screen shows.
    pub(crate) fn container_at(&self, world: &str, pos: Pos) -> Option<(Kind, Vec<Pos>)> {
        let chunks = self.chunks.get(world)?;
        resolve(chunks.registry()?, |at| chunks.state(at), pos)
    }

    /// Whether the block at `pos` is still of `kind` and has its block entity.
    pub(super) fn holds_entity(&self, world: &str, pos: Pos, kind: Kind) -> bool {
        let chunks = self.chunks.get(world);
        chunks.is_some_and(|c| c.block_entity(pos).is_some())
            && self.container_at(world, pos).map(|c| c.0) == Some(kind)
    }

    /// What the block entity at `pos` holds; empty for a block that never held anything.
    pub(crate) fn read_container(&self, world: &str, pos: Pos) -> ContainerData {
        let data = &self.inventories.data;
        let nbt = self.chunks.get(world).and_then(|c| c.block_entity(pos));
        if nbt.is_some() {
            if let Some(active) = self.inventories.furnaces.get(world, pos) {
                return active.data();
            }
            if let Some(active) = self.inventories.stands.get(world, pos) {
                return active.data();
            }
            if let Some(active) = self.inventories.campfires.get(&(world.to_owned(), pos)) {
                return active.clone();
            }
        }
        match (&data.format, nbt) {
            (Some(format), Some(nbt)) => format.read(&data.table, nbt),
            _ => ContainerData::default(),
        }
    }

    /// Writes the contents into the block entity, so the next save of the chunk keeps them.
    pub(crate) fn write_container(
        &mut self,
        world: &str,
        pos: Pos,
        kind: Kind,
        data: &ContainerData,
    ) {
        let Some((entity, _)) = kind.entity() else {
            return;
        };
        let Some(format) = self.inventories.data.format.clone() else {
            return;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let old = chunks.block_entity(pos).unwrap_or_default().to_vec();
        chunks.set_block_entity(pos, format.write(&old, entity, data));
        if kind == Kind::Bookshelf {
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            Editor::new(chunks, changed).show_books(pos, data);
        }
        let chunk = orewyn_shared::world::ChunkPos::of_block(pos[0], pos[2]);
        self.blocks.stored.insert((world.to_owned(), chunk));
        self.tell_comparators(world, pos);
    }

    /// Keeps the new contents of a block, and takes up the work that they give it.
    pub(crate) fn put_contents(&mut self, world: &str, pos: Pos, kind: Kind, data: &ContainerData) {
        match kind {
            Kind::Furnace(_) => self.wake_furnace(world, pos, data),
            Kind::Brewing => self.wake_stand(world, pos, data),
            Kind::Campfire => self.start_campfire(world, pos, data),
            Kind::Shelf => {
                self.write_container(world, pos, kind, data);
                self.show_block_entity(world, pos);
            }
            _ => self.write_container(world, pos, kind, data),
        }
    }

    /// Tells the comparators that read the container at `pos` that its contents changed.
    pub(crate) fn tell_comparators(&mut self, world: &str, pos: Pos) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.live.items = Some(Arc::clone(&self.inventories.data));
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        Editor::new(chunks, changed).tell_comparators(pos);
    }

    /// The slots of one block of a container.
    pub(crate) fn container_slots(
        &self,
        world: &str,
        pos: Pos,
        size: u8,
    ) -> Vec<Option<ItemStack>> {
        let mut slots = vec![None; usize::from(size)];
        for (at, stack) in self.read_container(world, pos).items {
            if let Some(slot) = slots.get_mut(usize::from(at)) {
                *slot = Some(stack);
            }
        }
        slots
    }
}
