//! Items in the simulation, which has chunks and no players or entities.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{Dispensed, Flags, Held, Pos};
use orewyn_shared::world::ticks::Reaction;

use super::{Store, ask, cart_tick, craft, dispense, hopper, jukebox};
use crate::kernel::blocks::react::{Reactor, Watched};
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

    fn read_block(&mut self, pos: Pos) -> ContainerData {
        let items = self.items();
        match (&items.format, self.chunks.block_entity(pos)) {
            (Some(format), Some(nbt)) => format.read(&items.table, nbt),
            _ => ContainerData::default(),
        }
    }

    fn set_state(&mut self, pos: Pos, state: u32) {
        Editor::new(self.chunks, self.changed).change(pos, state, Flags::SHAPES);
    }

    fn set_record(&mut self, pos: Pos, state: u32) {
        Editor::new(self.chunks, self.changed).change(pos, state, Flags::ALL);
    }

    fn signal_changed(&mut self, pos: Pos) {
        Editor::new(self.chunks, self.changed).notify(pos);
    }

    fn use_item(&mut self, used: &Dispensed<'_>) -> Option<Held> {
        let (reaction, held) = ask(self.chunks, used)?;
        self.react(reaction);
        Some(held)
    }

    fn react(&mut self, reaction: Reaction) {
        let mut deferred = Vec::new();
        Reactor {
            editor: Editor::new(self.chunks, self.changed),
            world: "sim",
            actor: None,
            watched: Watched::default(),
            deferred: &mut deferred,
        }
        .react(reaction);
    }

    fn write_block(&mut self, pos: Pos, kind: Kind, data: &ContainerData) {
        let items = self.items();
        let (Some(format), Some((entity, _))) = (&items.format, kind.entity()) else {
            return;
        };
        let old = self.chunks.block_entity(pos).unwrap_or_default().to_vec();
        self.chunks
            .set_block_entity(pos, format.write(&old, entity, data));
        if kind == Kind::Bookshelf {
            Editor::new(self.chunks, self.changed).show_books(pos, data);
        } else if kind == Kind::Lectern {
            Editor::new(self.chunks, self.changed).show_lectern(pos, data);
        }
        Editor::new(self.chunks, self.changed).tell_comparators(pos);
        if kind == Kind::Jukebox {
            jukebox::written(self, pos, data);
        }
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
    if let Some((kind, _)) = store.container(pos, None) {
        store.write_block(pos, kind, data);
    }
}

/// Writes the book of the lectern at `pos`, which no hopper reaches.
pub(crate) fn write_lectern(
    chunks: &mut WorldChunks,
    changed: &mut Changed,
    pos: Pos,
    data: &ContainerData,
) {
    Simulated { chunks, changed }.write_block(pos, Kind::Lectern, data);
}

/// Disables slots of the crafter at `pos`, as the set-up of a recorded case does.
pub(crate) fn disable(chunks: &mut WorldChunks, changed: &mut Changed, pos: Pos, slots: u16) {
    let mut store = Simulated { chunks, changed };
    if let Some((kind, _)) = store.container(pos, None) {
        let mut data = store.read_block(pos);
        data.disabled = slots;
        store.write_block(pos, kind, &data);
    }
}

/// What the container block at `pos` holds.
pub(crate) fn contents(chunks: &mut WorldChunks, changed: &mut Changed, pos: Pos) -> ContainerData {
    Simulated { chunks, changed }.read_block(pos)
}

/// Runs the dispensers whose tick ran, then every hopper cart, hopper and jukebox.
pub(crate) fn tick(chunks: &mut WorldChunks, changed: &mut Changed) {
    let dispensing = std::mem::take(&mut chunks.live.dispensing);
    let all = chunks.live.hoppers.in_order();
    let carts = chunks.carts.hoppers();
    // Vanilla ticks a jukebox only while it holds a disc, so it ticks after the hoppers that
    // were there before it, and not in the tick that its disc goes in.
    let playing: Vec<Pos> = chunks.live.jukeboxes.keys().copied().collect();
    let mut store = Simulated { chunks, changed };
    for pos in dispensing {
        dispense::dispense(&mut store, pos);
    }
    craft::cool_down(&mut store);
    // Entities tick before block entities.
    for (cart, _) in carts {
        cart_tick::tick_cart(&mut store, cart);
    }
    for pos in all {
        hopper::tick(&mut store, pos);
    }
    for pos in playing {
        jukebox::advance(&mut store, pos);
    }
}
