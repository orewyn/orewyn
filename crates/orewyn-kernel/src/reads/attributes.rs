//! What plugins read of the attributes of players and mobs that they name by UUID, while a
//! plugin imports the calls
//! ([ADR-0784](../../../../docs/adr/ADR-0784-plugins-read-the-attributes-of-any-entity.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use uuid::Uuid;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::NamedAttributes;
use crate::kernel::worlds::table::Writer;
use crate::model::AttributesRead;

/// What was published last.
#[derive(Debug, Default)]
pub(super) struct Published {
    /// Whether the table has been published once.
    primed: bool,
    mobs: BTreeMap<EntityId, Uuid>,
    players: BTreeSet<Uuid>,
}

impl State {
    pub(super) fn publish_attributes(&mut self, changed: &[EntityId]) {
        if !self.worlds.wants_named_attributes() {
            return;
        }
        let worlds = Arc::clone(&self.worlds);
        let mut published = std::mem::take(&mut self.reads.attributes);
        let all = (!published.primed).then(|| self.all_entities());
        let changed = all.as_deref().unwrap_or(changed);
        published.primed = true;
        worlds.update_named_attributes(|held| {
            self.attributes_of_mobs(&mut published.mobs, held, changed);
            self.attributes_of_players(&mut published.players, held);
        });
        self.reads.attributes = published;
    }

    /// A mob that did not change keeps what was published of it.
    fn attributes_of_mobs(
        &self,
        mobs: &mut BTreeMap<EntityId, Uuid>,
        held: &mut Writer<'_, NamedAttributes>,
        changed: &[EntityId],
    ) {
        // All that is gone goes first: a new entity may have the UUID of an old one.
        for id in changed {
            let now = self.entities.all.get(id).map(|e| e.uuid);
            if let Some(&old) = mobs.get(id)
                && now != Some(old)
            {
                held.remove(&old);
                mobs.remove(id);
            }
        }
        for &id in changed {
            let living = self.entities.all.get(&id).filter(|_| self.is_living(id));
            let Some(e) = living else {
                continue;
            };
            mobs.insert(id, e.uuid);
            publish(held, e.uuid, self.mob_attributes(id, e));
        }
    }

    /// `ponytail:` every player is looked at each tick. Upgrade path: mark the players whose
    /// attributes a plugin changed.
    fn attributes_of_players(
        &self,
        players: &mut BTreeSet<Uuid>,
        held: &mut Writer<'_, NamedAttributes>,
    ) {
        players.retain(|uuid| {
            let stays = self.players.contains_key(uuid);
            if !stays {
                held.remove(uuid);
            }
            stays
        });
        for (&uuid, &player) in &self.players {
            players.insert(uuid);
            publish(held, uuid, self.player_attributes(player));
        }
    }
}

/// Writes `now`, unless the map holds it already.
fn publish(held: &mut Writer<'_, NamedAttributes>, uuid: Uuid, now: AttributesRead) {
    if held.get(&uuid).is_none_or(|old| **old != now) {
        held.insert(uuid, Arc::new(now));
    }
}
