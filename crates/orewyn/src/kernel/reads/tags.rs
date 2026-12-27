//! What plugins read of the tags of players and entities
//! ([ADR-0672](../../../../../docs/adr/ADR-0672-plugins-tag-any-entity.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use uuid::Uuid;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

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

    /// The UUID of an entity or a player.
    fn any_uuid(&self, id: EntityId) -> Option<Uuid> {
        let entity = self.entities.all.get(&id).map(|e| e.uuid);
        entity.or_else(|| self.uuid_of(id))
    }
}
