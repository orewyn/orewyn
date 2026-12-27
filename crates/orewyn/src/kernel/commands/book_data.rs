//! What a written book is filled in from: the entities and blocks of the running world.

use super::Source;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::command::ArgKind;
use crate::model::item::ContainerFormat;
use crate::model::{DataSource, Reader, Shown};
use crate::wire::{Nbt, NbtCompound};

pub(super) struct BookReader<'a> {
    pub state: &'a State,
    /// Who the book is filled in for.
    pub by: &'a Source,
    pub format: &'a dyn ContainerFormat,
}

impl Reader for BookReader<'_> {
    fn find(&mut self, selector: &str) -> Result<Vec<Shown>, String> {
        let found = self.state.find(self.by, &ArgKind::Entities, selector)?;
        Ok(found.into_iter().map(|id| self.state.shown(id)).collect())
    }

    fn data(&mut self, source: DataSource<'_>) -> Result<Vec<NbtCompound>, String> {
        match source {
            DataSource::Entity(selector) => {
                let found = self.state.find(self.by, &ArgKind::Entities, selector)?;
                let data = found.into_iter().filter_map(|id| self.entity(id));
                Ok(data.collect())
            }
            DataSource::Block(at) => {
                let valid = self.state.vec3(self.by, at, false);
                valid.ok_or("Expected a block position")?;
                Ok(self.block(at).into_iter().collect())
            }
        }
    }
}

impl BookReader<'_> {
    /// The data of an entity as a save would hold it.
    ///
    /// ponytail: what only the running world knows of a player besides its UUID, such as its
    /// motion, is left out, as its file leaves it out. Upgrade path: write it here.
    fn entity(&self, id: EntityId) -> Option<NbtCompound> {
        let state = self.state;
        if let Some((uuid, _)) = state.players.iter().find(|(_, e)| **e == id) {
            let mut data = self.format.player_data(&state.saved_now(id)?);
            let parts = uuid.as_bytes().as_chunks::<4>().0.iter();
            let parts = parts.map(|c| i32::from_be_bytes(*c)).collect();
            data.insert("UUID", Nbt::IntArray(parts));
            return Some(data);
        }
        let mut data = self.format.entity_data(&state.record(id)?)?;
        // A save leaves out the health of a mob that was not hurt.
        let health = state.entities.all.get(&id).and_then(|e| state.health_of(e));
        if let Some(health) = health {
            data.insert("Health", Nbt::Float(health));
        }
        Some(data)
    }

    /// The block entity at these coordinates, with its position, if it is loaded.
    fn block(&self, at: &str) -> Option<NbtCompound> {
        let world = &self.by.world;
        let pos = self.state.block_pos(self.by, world, at).ok()?;
        let mut bytes = self.state.chunks.get(world)?.block_entity(pos)?;
        let mut data = NbtCompound::decode_stored(&mut bytes).ok()?;
        for (key, value) in ["x", "y", "z"].into_iter().zip(pos) {
            data.insert(key, Nbt::Int(value));
        }
        Some(data)
    }
}

impl State {
    /// An entity as a selector in a book shows it.
    fn shown(&self, id: EntityId) -> Shown {
        if let Some((&uuid, _)) = self.players.iter().find(|(_, e)| **e == id) {
            return Shown {
                name: Some(self.player_name(id)),
                entity: Some(("player", uuid)),
            };
        }
        let entity = self.entities.all.get(&id);
        let named = entity.is_none_or(|e| e.custom_name().is_some());
        let entity = entity.and_then(|e| Some((e.kind.info()?.name, e.uuid)));
        Shown {
            name: (named || entity.is_none()).then(|| self.entity_name(id)),
            entity,
        }
    }
}
