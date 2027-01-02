//! What a plugin did to a mob for a player, which the advancements of the player hear of.

use uuid::Uuid;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{BlockDeed, Deed, DeedItem, Handover};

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

    /// Tells the advancements of an item that a plugin passed between the player and the
    /// entity `other`, which is in the player's world.
    pub(crate) fn handover_elsewhere(
        &mut self,
        player: EntityId,
        how: Handover,
        other: Uuid,
        item: DeedItem,
    ) {
        let Some(other) = self.id_beside(player, other) else {
            return;
        };
        self.deed_about(player, other, |entity| Deed::Handover { how, entity, item });
    }

    /// Tells the advancements of an item that an allay of a plugin dropped at `pos`.
    pub(crate) fn allay_drop_elsewhere(&mut self, player: EntityId, pos: [i32; 3], item: DeedItem) {
        let centre = pos.map(|v| f64::from(v) + 0.5);
        let (Some(block), Some(at)) = (
            self.deed_block(player, pos),
            self.whereabouts(player, centre),
        ) else {
            return;
        };
        self.deed(player, || Deed::Block {
            how: BlockDeed::AllayDroppedOn,
            block,
            at,
            tool: Some(item),
            smokey: false,
        });
    }

    /// The entity `uuid` in the player's world.
    fn id_beside(&self, player: EntityId, uuid: Uuid) -> Option<EntityId> {
        let world = self.members.get(&player);
        self.any_by_uuid(uuid).filter(|id| {
            let found = self.entities.all.get(id);
            found.is_some_and(|e| Some(e.world()) == world)
        })
    }

    /// The type, with its namespace, of the entity `uuid` in the player's world.
    fn type_beside(&self, player: EntityId, uuid: Uuid) -> Option<String> {
        let found = self.entities.all.get(&self.id_beside(player, uuid)?);
        let kind = found.and_then(|e| e.kind.info());
        kind.map(|k| format!("minecraft:{}", k.name))
    }
}
