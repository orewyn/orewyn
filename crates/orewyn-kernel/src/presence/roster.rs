//! Who is online: one list that every world reads, so that a step can look up a player of
//! another world, and what [`super::away`] saw of each before the steps ([ADR-3982](../../../../docs/adr/ADR-3982-a-world-runs-until-plugins-must-hear-it.md)).

use std::collections::BTreeMap;
use std::sync::Arc;

use uuid::Uuid;

use crate::kernel::presence::away::Glance;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    uuid: Uuid,
    name: String,
    world: String,
}

/// The players who are online. It changes only when one joins, leaves or changes world,
/// which is also when a name can change. Only the tick thread changes it, between steps.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Roster {
    rows: BTreeMap<EntityId, Row>,
    entities: BTreeMap<Uuid, EntityId>,
    /// What a step may ask of each player of another world, as of [`State::note_players`].
    pub(super) glances: Arc<BTreeMap<EntityId, Glance>>,
}

impl Roster {
    /// Whether `id` is a player, in whichever world.
    pub(crate) fn has(&self, id: EntityId) -> bool {
        self.rows.contains_key(&id)
    }

    /// The entity of the player with `uuid`.
    pub(crate) fn entity(&self, uuid: Uuid) -> Option<EntityId> {
        self.entities.get(&uuid).copied()
    }

    pub(crate) fn uuid(&self, id: EntityId) -> Option<Uuid> {
        self.rows.get(&id).map(|row| row.uuid)
    }

    pub(crate) fn name(&self, id: EntityId) -> Option<&str> {
        self.rows.get(&id).map(|row| row.name.as_str())
    }

    /// Whether the player `id` is in `world`.
    pub(crate) fn is_in(&self, id: EntityId, world: &str) -> bool {
        self.rows.get(&id).is_some_and(|row| row.world == world)
    }
}

impl State {
    /// The list as `players` and `members` have it now.
    fn list_players(&self) -> Roster {
        let row = |(&uuid, &entity): (&Uuid, &EntityId)| {
            let world = self.members.get(&entity).cloned().unwrap_or_default();
            let name = self.profile_name(entity);
            (entity, Row { uuid, name, world })
        };
        Roster {
            rows: self.players.iter().map(row).collect(),
            entities: self.players.iter().map(|(&u, &e)| (u, e)).collect(),
            glances: Arc::clone(&self.roster.glances),
        }
    }

    /// Makes the shared list again, after a player joined, left or changed world.
    pub(crate) fn relist_players(&mut self) {
        self.roster = Arc::new(self.list_players());
    }

    /// The UUID of a player who is here.
    pub(crate) fn uuid_of(&self, player: EntityId) -> Option<Uuid> {
        self.roster.uuid(player)
    }

    /// Reports a change of `players` or `members` that left the list behind.
    #[cfg(debug_assertions)]
    pub(crate) fn check_roster(&self) {
        debug_assert_eq!(*self.roster, self.list_players(), "the list of players");
    }
}
