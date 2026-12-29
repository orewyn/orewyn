//! What a written book is filled in from: the entities and blocks of the running world.

use std::borrow::Cow;
use std::collections::BTreeMap;

use super::Source;
use crate::kernel::nbt_data::Storages;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::command::ArgKind;
use crate::model::item::ContainerFormat;
use crate::model::{DataSource, Reader, Shown, empty_compound, storage_id};

pub(super) struct BookReader<'a> {
    pub state: &'a State,
    /// Who the book is filled in for.
    pub by: &'a Source,
    pub format: &'a dyn ContainerFormat,
    /// The command storage namespaces that the book has read, so that a saved one is read
    /// from disk once for the whole book.
    pub storages: BTreeMap<String, Cow<'a, Storages>>,
}

impl Reader for BookReader<'_> {
    fn find(&mut self, selector: &str) -> Result<Vec<Shown>, String> {
        let found = self.state.find(self.by, &ArgKind::Entities, selector)?;
        Ok(found.into_iter().map(|id| self.state.shown(id)).collect())
    }

    fn data(&mut self, source: DataSource<'_>) -> Result<Vec<Vec<u8>>, String> {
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
            DataSource::Storage(id) => Ok(vec![self.storage(id)?]),
        }
    }
}

impl BookReader<'_> {
    /// The data of an entity as a save would hold it.
    ///
    /// ponytail: what only the running world knows of a player besides its UUID, such as its
    /// motion, is left out, as its file leaves it out. Upgrade path: write it there.
    fn entity(&self, id: EntityId) -> Option<Vec<u8>> {
        let state = self.state;
        if let Some((&uuid, _)) = state.players.iter().find(|(_, e)| **e == id) {
            return Some(self.format.player_data(&state.saved_now(id)?, uuid));
        }
        let health = state.entities.all.get(&id).and_then(|e| state.health_of(e));
        self.format.entity_data(&state.record(id)?, health)
    }

    /// The compound of a command storage, empty where nothing was stored, as in vanilla.
    fn storage(&mut self, id: &str) -> Result<Vec<u8>, String> {
        let (namespace, path) = storage_id(id).ok_or("Invalid storage ID")?;
        if !self.storages.contains_key(namespace) {
            let read = self.state.command_storages(namespace)?;
            self.storages.insert(namespace.to_owned(), read);
        }
        let held = self.storages.get(namespace).and_then(|all| all.get(path));
        Ok(held.map_or_else(empty_compound, Clone::clone))
    }

    /// The block entity at these coordinates, if it is loaded.
    fn block(&self, at: &str) -> Option<Vec<u8>> {
        let world = &self.by.world;
        let position = self.state.block_pos(self.by, world, at).ok()?;
        let bytes = self.state.chunks.get(world)?.block_entity(position)?;
        self.format.block_entity_data(bytes, position)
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
        let entity = entity.or_else(|| self.chunked(id).map(|c| (c.kind, c.uuid)));
        Shown {
            name: (named || entity.is_none()).then(|| self.entity_name(id)),
            entity,
        }
    }
}
