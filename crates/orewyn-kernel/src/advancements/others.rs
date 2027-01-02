//! The entities that deeds are about.

use super::item;
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::appearance::variant_of;
use crate::model::{Deed, DeedEntity, DeedItem, EquipmentSlot};

const SLOTS: [EquipmentSlot; 7] = [
    EquipmentSlot::MainHand,
    EquipmentSlot::OffHand,
    EquipmentSlot::Head,
    EquipmentSlot::Chest,
    EquipmentSlot::Legs,
    EquipmentSlot::Feet,
    EquipmentSlot::Body,
];

fn worn_by_mob(mob: &Entity) -> [Option<DeedItem>; 7] {
    SLOTS.map(|slot| mob.gear.as_deref().and_then(|g| g.get(slot)).map(item))
}

impl State {
    /// What a player holds and wears, in the order of [`DeedEntity::equipment`] without
    /// the body slot, which a player has not.
    pub(super) fn worn_by_player(&mut self, player: EntityId) -> [Option<DeedItem>; 6] {
        let held = self.inventory(player).held().map(item);
        let own = &self.inventory(player).own;
        let slot = |i: usize| own.get(i).and_then(Option::as_ref).map(item);
        // The off hand, then the armour from the head down.
        [held, slot(45), slot(5), slot(6), slot(7), slot(8)]
    }

    /// The player or mob `id` as advancements look at it. Read it before its gear drops.
    pub(crate) fn deed_entity(&mut self, id: EntityId) -> Option<Box<DeedEntity>> {
        if let Some(world) = self.members.get(&id).cloned() {
            let position = self.activity.positions.get(&id)?.block();
            let [main, off, head, chest, legs, feet] = self.worn_by_player(id);
            return Some(Box::new(DeedEntity {
                kind: "minecraft:player".to_owned(),
                at: self.whereabouts_in(&world, position)?,
                baby: false,
                equipment: [main, off, head, chest, legs, feet, None],
                variant: None,
            }));
        }
        let mob = self.entities.all.get(&id)?;
        let name = mob.kind.info()?.name;
        let variant = variant_of(name, &mob.metadata);
        Some(Box::new(DeedEntity {
            kind: format!("minecraft:{name}"),
            at: self.whereabouts_in(mob.world(), mob.position)?,
            baby: mob.life.is_baby(),
            equipment: worn_by_mob(mob),
            variant: variant.map(|v| format!("minecraft:{v}")),
        }))
    }

    /// Tells the player's advancements of a deed that is about the entity `about`.
    pub(crate) fn deed_about(
        &mut self,
        player: EntityId,
        about: EntityId,
        deed: impl FnOnce(Box<DeedEntity>) -> Deed,
    ) {
        if !self.advancements.contains_key(&player) && self.world_without(player).is_none() {
            return;
        }
        if let Some(about) = self.deed_entity(about) {
            self.deed(player, || deed(about));
        }
    }
}
