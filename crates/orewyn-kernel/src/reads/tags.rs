//! What plugins read of the tags of players and entities
//! ([ADR-0672](../../../../docs/adr/ADR-0672-plugins-tag-any-entity.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use uuid::Uuid;

use crate::kernel::boat::Boats;
use crate::kernel::entities::tags::tags_in;
use crate::kernel::minecart::Carts;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Vehicle;
use crate::kernel::worlds::NamedTags;

/// The UUID under which each tagged one is published, to find it once it is gone.
pub(super) type Tagged = BTreeMap<EntityId, Uuid>;

impl State {
    pub(super) fn publish_tags(&mut self) {
        let changed = self.entities.tags.take_changed();
        if changed.is_empty() {
            return;
        }
        let worlds = Arc::clone(&self.worlds);
        let mut tagged = std::mem::take(&mut self.reads.tags);
        worlds.update_named_tags(|held| {
            // All that was published goes first: a new entity may have the UUID of an old one.
            for id in &changed {
                if let Some(uuid) = tagged.remove(id) {
                    held.remove(&uuid);
                }
            }
            for &id in &changed {
                let tags: Arc<[String]> = self.entities.tags.saved(id).into();
                if let Some(uuid) = self.any_uuid(id).filter(|_| !tags.is_empty()) {
                    tagged.insert(id, uuid);
                    held.insert(uuid, tags);
                }
            }
            debug_assert!(
                self.entities
                    .tags
                    .tagged()
                    .all(|id| tagged.contains_key(&id)),
                "a tag was not published"
            );
        });
        self.reads.tags = tagged;
    }

    /// The tags of minecarts, boats and placed entities, while a plugin imports `tags`.
    pub(super) fn publish_chunked_tags(&self) {
        if !self.worlds.wants_chunked_tags() {
            return;
        }
        // ponytail: decodes the saved data of every cart, boat and placed entity of the
        // loaded chunks each tick; keep the map as they change once a profile shows it.
        let mut all = NamedTags::new();
        let mut put = |uuid: Uuid, nbt: &[u8]| {
            let tags = tags_in(nbt);
            if !tags.is_empty() {
                all.insert(uuid, tags.into_iter().collect::<Vec<_>>().into());
            }
        };
        for (world, chunks) in &self.chunks {
            for (number, cart) in chunks.carts.iter() {
                put(Carts::uuid(world, number), cart.nbt());
            }
            for (number, boat) in chunks.boats.iter() {
                put(Boats::uuid(world, number), boat.nbt());
            }
            for chunk in chunks.placed_chunks() {
                for placed in chunk.placed.iter().flatten() {
                    put(Uuid::from_bytes(placed.uuid), &placed.nbt);
                }
            }
        }
        self.worlds.publish_chunked_tags(all);
    }

    /// The UUID of an entity or a player.
    fn any_uuid(&self, id: EntityId) -> Option<Uuid> {
        let entity = self.entities.all.get(&id).map(|e| e.uuid);
        entity.or_else(|| self.uuid_of(id))
    }
}
