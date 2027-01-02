//! What `equip` of `host:entities/any` puts into the hands and on the body.

use crate::kernel::entities::Entity;
use crate::kernel::item_flow::Cause;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;
use crate::model::item::ItemStack;

impl State {
    /// Whether it is a mob with a body, which takes damage and wears gear.
    fn can_be_hurt(&self, id: EntityId) -> bool {
        self.entities.all.get(&id).is_some_and(Entity::has_body)
    }

    pub(super) fn equip_player(
        &mut self,
        id: EntityId,
        slots: Vec<(EquipmentSlot, Option<ItemStack>)>,
    ) {
        if self.deaths.is_dead(id) {
            return;
        }
        self.player_flow(id, None, Cause::Plugin);
        let inventory = self.inventory(id);
        for (slot, stack) in slots {
            let at = inventory.index_of(slot);
            if let Some(held) = inventory.own.get_mut(at) {
                *held = stack;
            }
        }
        self.show_window(id);
    }

    pub(super) fn equip_mob(
        &mut self,
        id: EntityId,
        slots: Vec<(EquipmentSlot, Option<ItemStack>)>,
    ) {
        // What a fallen mob drops is decided already.
        if !self.can_be_hurt(id) || self.fallen(id) {
            return;
        }
        for (slot, stack) in slots {
            self.set_gear(id, slot, stack);
        }
    }
}
