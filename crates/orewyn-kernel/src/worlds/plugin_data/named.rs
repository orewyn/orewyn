//! The entities that a plugin names by UUID, which are those that no plugin spawned, such
//! as a zombie of the spawn cycle or a placed armour stand
//! ([ADR-0471](../../../../../docs/adr/ADR-0471-entities-are-named-by-uuid-for-stored-data.md)).

use std::sync::Arc;

use uuid::Uuid;

use super::super::mark::Mark;
use super::super::published::Wanted;
use super::super::table::{Table, Writer};
use super::super::{Worlds, lock_err};
use super::rides::Seatings;
use crate::model::AttributesRead;
use orewyn_contracts::contracts::Handle;

/// What each entity of a world holds, by its world and UUID.
pub(crate) type NamedValues = imbl::OrdMap<(String, Uuid), Arc<[u8]>>;

/// The tags of each player and entity that has one, sorted.
pub(crate) type NamedTags = imbl::OrdMap<Uuid, Arc<[String]>>;

/// How high above its feet the eyes of each player and entity are.
pub(crate) type EyeHeights = imbl::OrdMap<Uuid, f32>;
/// The attributes of each player and living entity.
pub(crate) type NamedAttributes = imbl::OrdMap<Uuid, Arc<AttributesRead>>;

/// What plugins read of entities that they name by UUID, published by the kernel while a
/// plugin may ask.
#[derive(Debug, Default)]
pub(crate) struct NamedEntities {
    values: Wanted<NamedValues>,
    /// Published whether wanted or not: only what changes costs anything.
    tags: Table<NamedTags>,
    /// Those of minecarts, boats and placed entities.
    chunked_tags: Wanted<NamedTags>,
    eyes: Wanted<EyeHeights>,
    attributes: Wanted<NamedAttributes>,
    pub(super) seatings: Wanted<Seatings>,
}

impl NamedEntities {
    pub(in super::super) fn freeze(&self) -> Self {
        Self {
            values: self.values.freeze(),
            tags: self.tags.freeze(),
            chunked_tags: self.chunked_tags.freeze(),
            eyes: self.eyes.freeze(),
            attributes: self.attributes.freeze(),
            seatings: self.seatings.freeze(),
        }
    }

    /// [`NamedEntities::freeze`] for a publication.
    pub(in super::super) fn publish(&self) -> Self {
        Self {
            values: self.values.publish(),
            tags: self.tags.publish(),
            chunked_tags: self.chunked_tags.publish(),
            eyes: self.eyes.publish(),
            attributes: self.attributes.publish(),
            seatings: self.seatings.publish(),
        }
    }

    pub(in super::super) fn changed(&self) -> bool {
        self.values.changed()
            || self.tags.changed()
            || self.chunked_tags.changed()
            || self.eyes.changed()
            || self.attributes.changed()
            || self.seatings.changed()
    }

    pub(in super::super) fn connect(&mut self, mark: &Mark) {
        self.values.connect(mark);
        self.tags.connect(mark);
        self.chunked_tags.connect(mark);
        self.eyes.connect(mark);
        self.attributes.connect(mark);
        self.seatings.connect(mark);
    }
}

impl Worlds {
    /// Says that a plugin imports the calls, so the kernel publishes the values from now on.
    pub fn want_named_entities(&self) {
        self.named.values.want();
    }

    pub(crate) fn wants_named_entities(&self) -> bool {
        self.named.values.is_wanted()
    }

    /// Changes what plugins read of the values of the entities.
    pub(crate) fn update_named_entities(&self, change: impl FnOnce(&mut Writer<'_, NamedValues>)) {
        if let Ok(mut held) = self.named.values.of.write() {
            change(&mut held);
        }
    }

    /// Changes what plugins read of the tags.
    pub(crate) fn update_named_tags(&self, change: impl FnOnce(&mut Writer<'_, NamedTags>)) {
        if let Ok(mut held) = self.named.tags.write() {
            change(&mut held);
        }
    }

    /// Says that a plugin imports `tags`, so that the kernel publishes those of minecarts,
    /// boats and placed entities from now on.
    pub fn want_chunked_tags(&self) {
        self.named.chunked_tags.want();
    }

    pub(crate) fn wants_chunked_tags(&self) -> bool {
        self.named.chunked_tags.is_wanted()
    }

    /// Replaces what plugins read of the tags of minecarts, boats and placed entities.
    pub(crate) fn publish_chunked_tags(&self, all: NamedTags) {
        if let Ok(mut held) = self.named.chunked_tags.of.write()
            && *held != all
        {
            *held = all;
        }
    }

    /// The tags of the player or entity with a UUID, as the last tick left them.
    ///
    /// # Errors
    ///
    /// A poisoned lock.
    pub fn named_tags(&self, uuid: Uuid) -> Result<Vec<String>, String> {
        let tags = self.named.tags.read().map_err(|_| lock_err())?;
        let chunked = self.named.chunked_tags.of.read().map_err(|_| lock_err())?;
        let held = tags.get(&uuid).or_else(|| chunked.get(&uuid));
        Ok(held.map(|t| t.to_vec()).unwrap_or_default())
    }

    /// Says that a plugin imports `eye-height`, so the kernel publishes them from now on.
    pub fn want_eye_heights(&self) {
        self.named.eyes.want();
    }

    pub(crate) fn wants_eye_heights(&self) -> bool {
        self.named.eyes.is_wanted()
    }

    /// Changes what plugins read of the eye heights.
    pub(crate) fn update_eye_heights(&self, change: impl FnOnce(&mut Writer<'_, EyeHeights>)) {
        if let Ok(mut held) = self.named.eyes.of.write() {
            change(&mut held);
        }
    }

    /// Says that a plugin imports the reads, so the kernel publishes the attributes from now on.
    pub fn want_named_attributes(&self) {
        self.named.attributes.want();
    }

    pub(crate) fn wants_named_attributes(&self) -> bool {
        self.named.attributes.is_wanted()
    }

    /// Changes what plugins read of the attributes.
    pub(crate) fn update_named_attributes(
        &self,
        change: impl FnOnce(&mut Writer<'_, NamedAttributes>),
    ) {
        if let Ok(mut held) = self.named.attributes.of.write() {
            change(&mut held);
        }
    }

    /// How high above its feet the eyes of the player or entity with a UUID are, as the last
    /// tick left them.
    ///
    /// # Errors
    ///
    /// A poisoned lock.
    pub fn eye_height(&self, uuid: Uuid) -> Result<Option<f32>, String> {
        let eyes = self.named.eyes.of.read().map_err(|_| lock_err())?;
        Ok(eyes.get(&uuid).copied())
    }

    /// The attributes of the player or living entity with a UUID, as the last tick left them.
    ///
    /// # Errors
    ///
    /// A poisoned lock, or no player or mob has the UUID.
    pub fn named_attributes(&self, uuid: Uuid) -> Result<Arc<AttributesRead>, String> {
        let attributes = self.named.attributes.of.read().map_err(|_| lock_err())?;
        let held = attributes.get(&uuid).map(Arc::clone);
        held.ok_or_else(|| format!("no player or mob has the UUID {uuid}"))
    }

    /// The world and UUID that name an entity, and what it held after the last tick.
    pub(super) fn named_entity(
        &self,
        world: Handle,
        uuid: Uuid,
    ) -> Result<((String, Uuid), Vec<u8>), String> {
        let name = (self.known(world)?, uuid);
        let values = self.named.values.of.read().map_err(|_| lock_err())?;
        let held = values.get(&name).map(|v| v.to_vec());
        let held = held.ok_or_else(|| format!("no entity {uuid} in this world"))?;
        Ok((name, held))
    }
}
