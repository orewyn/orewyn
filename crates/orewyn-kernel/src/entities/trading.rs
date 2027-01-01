//! What a plugin did to a mob for a player, which the advancements of the player hear of.

use uuid::Uuid;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Deed, DeedItem};

impl State {
    /// Tells the advancements of a trade that a plugin ran with `villager`, which is in the
    /// player's world.
    pub(crate) fn traded_elsewhere(&mut self, player: EntityId, villager: Uuid, item: DeedItem) {
        let Some(villager) = self.type_beside(player, villager) else {
            return;
        };
        self.deed(player, || Deed::Traded { villager, item });
    }

    /// Tells the advancements of gear that a plugin sheared off `mob`, which is in the
    /// player's world.
    pub(crate) fn sheared_elsewhere(&mut self, player: EntityId, mob: Uuid, item: DeedItem) {
        let Some(mob) = self.type_beside(player, mob) else {
            return;
        };
        self.deed(player, || Deed::ShearedEquipment(mob, item));
    }

    /// The type, with its namespace, of the entity `uuid` in the player's world.
    fn type_beside(&self, player: EntityId, uuid: Uuid) -> Option<String> {
        let world = self.members.get(&player);
        let kind = self
            .any_by_uuid(uuid)
            .and_then(|id| self.entities.all.get(&id))
            .filter(|e| Some(e.world()) == world)
            .and_then(|e| e.kind.info());
        kind.map(|k| format!("minecraft:{}", k.name))
    }
}
