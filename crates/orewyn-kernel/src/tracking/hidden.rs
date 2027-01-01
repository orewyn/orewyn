//! What plugins hide from whom: players, NPCs and plugin entities that some viewers do not
//! see ([ADR-0363](../../../../docs/adr/ADR-0363-plugins-hide-entities-from-viewers.md)).

mod split;
use std::collections::BTreeMap;

use uuid::Uuid;

use super::rules::{Rules, Subject};
use super::scene::Player;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{NpcKey, Sight};

/// Who does not see what, as the last tracking pass resolved the rules.
pub(super) type Unseen = BTreeMap<(EntityId, EntityId), Sight>;

/// What the kernel keeps about hidden entities.
#[derive(Debug, Default)]
pub(super) struct Hidden {
    pub(super) rules: Rules<Sight>,
    pub(super) unseen: Unseen,
}

impl Hidden {
    /// Whether `viewer` does not see `entity`.
    pub(super) fn hides(&self, viewer: EntityId, entity: EntityId) -> bool {
        self.unseen.contains_key(&(viewer, entity))
    }

    /// Whether `viewer` does not even see `player` in the tab list.
    pub(super) fn unlists(&self, viewer: EntityId, player: EntityId) -> bool {
        self.unseen.get(&(viewer, player)) == Some(&Sight::Unlisted)
    }

    /// Whether the server list ping and Query leave `player` out.
    pub(super) fn vanished(&self, player: Uuid) -> bool {
        self.rules
            .for_everyone(&Subject::Player(player), Sight::Unlisted)
    }
}

impl State {
    /// Resolves the rules to the entities that are here now, for this tick's pass.
    pub(super) fn resolve_hidden(&mut self, players: &[Player]) {
        self.tracking.hidden.unseen = self.resolve_rules(&self.tracking.hidden.rules, players);
    }

    /// The players that `/list`, the command suggestions and `waypoint list` of `viewer` name: all but those
    /// unlisted for it. The console, `None`, is told of everyone. It reads the rules and not
    /// the last tracking pass, so that one who just joined is not named.
    pub(crate) fn named_players(&self, viewer: Option<EntityId>) -> impl Iterator<Item = EntityId> {
        let mut players = self.players.iter();
        let viewer = players.find(|(_, e)| Some(**e) == viewer);
        let viewer = viewer.map(|(uuid, _)| *uuid);
        let rules = &self.tracking.hidden.rules;
        let named = move |target: Uuid| {
            viewer.is_none_or(|v| {
                v == target || rules.value(v, &Subject::Player(target)) != Sight::Unlisted
            })
        };
        let all = self.players.iter();
        all.filter(move |(uuid, _)| named(**uuid)).map(|(_, e)| *e)
    }

    /// Whether `listener` sees the player or NPC that a sound follows.
    pub(crate) fn sees_entity(&self, listener: EntityId, source: EntityId) -> bool {
        !self.tracking.hidden.hides(listener, source)
    }

    /// The UUID of the plugin's NPC with this number in the listener's world, when the
    /// listener sees it.
    pub(crate) fn seen_npc(&self, listener: EntityId, key: &NpcKey) -> Option<Uuid> {
        let uuid = self.npcs.uuid(&key.world, &key.plugin, key.number)?;
        let entity = self.tracking.npcs.id(uuid);
        entity
            .is_none_or(|e| self.sees_entity(listener, e))
            .then_some(uuid)
    }
}
