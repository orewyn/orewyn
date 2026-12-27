//! A mob that may pick up items takes better gear from the ground, as in vanilla 26.4.1.
//!
//! `ponytail:` the item goes without flying to the mob, and plugins do not hear of it.
//! Upgrade path: a pickup that names an entity, not a player, and an event for it.

use crate::kernel::entities::Role;
use orewyn_shared::world::game_rules::MOB_GRIEFING;
use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::combat::{armed_damage, armor};
use crate::kernel::entities::wounds::mob_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;
use crate::model::item::{ItemStack, KEPT_CHANCE, index_of, slot_for};

const SALT: u64 = 0x7069_636b;
/// How much further than its box a mob reaches, sideways.
const REACH: f64 = 1.0;
/// Half the width of an item, and its height.
const ITEM: (f64, f64) = (0.125, 0.25);
/// The slots that only take what the armour values allow.
const WORN: [EquipmentSlot; 4] = [
    EquipmentSlot::Head,
    EquipmentSlot::Chest,
    EquipmentSlot::Legs,
    EquipmentSlot::Feet,
];

impl State {
    pub(crate) fn tick_mob_pickup(&mut self) {
        let may = self.entities.all.with(Role::PicksUp);
        let may: Vec<(EntityId, String)> = may
            .into_iter()
            .filter_map(|id| Some((id, self.entities.all.get(&id)?)))
            .filter(|(_, e)| !e.wounds.is_dying() && self.simulates(e))
            .map(|(id, e)| (id, e.world().clone()))
            .collect();
        let takers: Vec<EntityId> = may
            .into_iter()
            .filter(|(_, world)| self.rules_of(world).bool(MOB_GRIEFING))
            .map(|(id, _)| id)
            .collect();
        for id in takers {
            for item in self.items_in_reach(id) {
                self.take_gear(id, item);
            }
        }
    }

    /// The items that lie where the mob can take them, in the order of their IDs.
    pub(super) fn items_in_reach(&mut self, id: EntityId) -> Vec<EntityId> {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return Vec::new();
        };
        let lying = self.entities.all.with_in(&world, Role::Loose);
        let Some(mob) = self.entities.all.get(&id) else {
            return Vec::new();
        };
        let Some((width, height)) = mob_size(mob) else {
            return Vec::new();
        };
        let side = width / 2.0 + REACH + ITEM.0;
        let [x, y, z] = mob.position;
        lying
            .into_iter()
            .filter_map(|id| Some((id, self.entities.all.get(&id)?)))
            .filter(|(_, e)| e.loose.as_ref().is_some_and(|l| l.delay == 0))
            .filter(|(_, e)| {
                let [ix, iy, iz] = e.position;
                (ix - x).abs() < side && (iz - z).abs() < side && iy < y + height && iy + ITEM.1 > y
            })
            .map(|(id, _)| id)
            .collect()
    }

    /// Takes the item of `item` if it is better than what the mob has where it goes.
    fn take_gear(&mut self, id: EntityId, item: EntityId) {
        let lying = self.entities.all.get(&item);
        let Some(stack) = lying.and_then(|e| e.loose.as_ref()?.item()).cloned() else {
            return;
        };
        let held = self.gear_slots(id);
        let mut slot = slot_for(stack.kind.equip);
        let mut better = self.beats(&stack, held[index_of(slot)].as_ref(), slot);
        // Armour that is no better than what is worn goes into an empty hand.
        if !better && WORN.contains(&slot) {
            slot = EquipmentSlot::MainHand;
            better = held[index_of(slot)].is_none();
        }
        if !better {
            return;
        }
        // Armour and the off hand take one; the main hand takes the stack.
        let taken = if slot == EquipmentSlot::MainHand {
            stack.count
        } else {
            1
        };
        let Some(put) = stack.with_count(taken) else {
            return;
        };
        self.drop_replaced(id, slot, held[index_of(slot)].clone());
        self.set_gear(id, slot, Some(put));
        if let Some(e) = self.entities.all.get_mut(&id) {
            e.gear.get_or_insert_default().chances[index_of(slot)] = KEPT_CHANCE;
            // What took something keeps it, so it stays.
            e.natural = None;
        }
        if taken == stack.count {
            self.remove_entity(item);
        } else {
            self.set_count(item, stack.count - taken);
        }
    }

    /// Lets go of what the new piece replaces, with its chance to drop.
    pub(super) fn drop_replaced(
        &mut self,
        id: EntityId,
        slot: EquipmentSlot,
        old: Option<ItemStack>,
    ) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let chance = e.gear.as_ref().map_or(0.0, |g| g.chances[index_of(slot)]);
        let (world, position) = (e.world().clone(), e.position);
        let roll = TickRandom::new(&[self.tick, SALT, id.0]).next_below(1000);
        let roll = f32::from(u16::try_from(roll).unwrap_or(0)) / 1000.0;
        if let Some(old) = old.filter(|_| (roll - 0.1).max(0.0) < chance) {
            self.drop_from_mob(&world, position, old);
        }
    }

    /// Whether a mob takes `new` for `old` in `slot`, as vanilla does.
    fn beats(&self, new: &ItemStack, old: Option<&ItemStack>, slot: EquipmentSlot) -> bool {
        let Some(old) = old else {
            return true;
        };
        let worth = |stack: &ItemStack| -> (f32, f32) {
            let name = stack.kind.name.as_str();
            if slot == EquipmentSlot::MainHand {
                (armed_damage(0.0, Some(name)), 0.0)
            } else {
                armor(name).map_or((0.0, 0.0), |a| (f32::from(a.armor), a.toughness))
            }
        };
        if slot == EquipmentSlot::OffHand || (WORN.contains(&slot) && self.binds(old)) {
            return false;
        }
        match worth(new).partial_cmp(&worth(old)) {
            Some(core::cmp::Ordering::Greater) => true,
            Some(core::cmp::Ordering::Equal) => {
                new.kind.id == old.kind.id
                    && (new.damage < old.damage
                        || self.enchantments_of(new).len() > self.enchantments_of(old).len())
            }
            _ => false,
        }
    }
}
