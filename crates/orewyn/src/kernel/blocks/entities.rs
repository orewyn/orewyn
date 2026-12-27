//! Block entities that plugins set, and the wake that lets them go on with a large build
//! ([ADR-0216](../../../../docs/adr/ADR-0216-large-builds-by-plugins.md)).

use crate::model::HostReply;
use orewyn_shared::world::behaviour::{BlockView, Pos};

use crate::kernel::chunks::Write;
use crate::kernel::inventory::container::Kind;
use crate::kernel::tick::State;

/// The sender of the wake.
const SENDER: &str = "host:blocks/write";

impl State {
    /// Sets the block entities that a plugin asked for, where there is a block.
    pub(crate) fn write_block_entities(&mut self, world: &str, entities: Vec<(Pos, Vec<u8>)>) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.load_for_write(&self.pool, entities.iter().map(|(p, _)| *p));
        let air = chunks.air();
        let mut written = Vec::new();
        for (pos, nbt) in entities {
            let Some(Write::Entity(pos, nbt)) = chunks.hold(Write::Entity(pos, nbt)) else {
                continue;
            };
            if chunks.state(pos).is_some_and(|s| s != air) {
                chunks.set_block_entity(pos, nbt);
                written.push(pos);
            }
        }
        for pos in written {
            self.block_entity_written(world, pos);
        }
    }

    /// What follows a block entity that was written: the viewers of the chunk and of an open
    /// screen see it, and a furnace, brewing stand or campfire goes on with the new contents.
    pub(crate) fn block_entity_written(&mut self, world: &str, pos: Pos) {
        self.blocks
            .entities
            .entry(world.to_owned())
            .or_default()
            .insert(pos);
        // A furnace or brewing stand that ran goes on with the new contents, not the old.
        if let Some((kind @ (Kind::Furnace(_) | Kind::Brewing), _)) = self.container_at(world, pos)
        {
            self.inventories.furnaces.forget(world, pos);
            self.inventories.stands.forget(world, pos);
            let data = self.read_container(world, pos);
            self.put_contents(world, pos, kind, &data);
        }
        // So does a campfire.
        if matches!(self.container_at(world, pos), Some((Kind::Campfire, _))) {
            self.inventories.campfires.remove(&(world.to_owned(), pos));
            let data = self.read_container(world, pos);
            self.wake_campfire(world, pos, data);
        }
        if matches!(self.container_at(world, pos), Some((Kind::Lectern, _))) {
            self.resolve_lectern_book(world, pos);
        }
        self.show_viewers(world, pos, None);
        self.tell_comparators(world, pos);
    }

    /// Delivers the message that `host:blocks/write.wake` asked for.
    pub(crate) fn wake(&mut self, plugin: String) {
        self.host_reply(
            SENDER,
            HostReply {
                plugin,
                ticket: 0,
                bytes: Vec::new(),
            },
        );
    }
}
