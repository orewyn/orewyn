//! What the mind of a plugin has a mob do with items: take a loose one into its hand, throw
//! or use up what it holds, and spawn with gear
//! ([ADR-0735](../../../../../docs/adr/ADR-0735-the-provider-of-mobs-carries-items-and-answers-clicks.md)).

use orewyn_shared::world::game_rules::MOB_GRIEFING;
use orewyn_shared::world::mobs::GearSlot;
use orewyn_shared::world::ticks::TickRandom;

use crate::kernel::entities::wounds::mob_size;
use crate::kernel::item_flow::{Cause, Holder};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::EquipmentSlot;
use crate::model::item::{DROP_CHANCE, ItemStack, KEPT_CHANCE, index_of};
use uuid::Uuid;

const SALT: u64 = 0x6172_6d73;
/// How fast a mob throws, in blocks a tick, as vanilla.
const THROW: f64 = 0.3;
/// The ticks before anyone takes what a mob threw, as vanilla.
const THROWN_DELAY: u32 = 10;

impl State {
    /// Throws what the mob holds, uses one of it up, takes a loose item and keeps what it
    /// holds, as its mind
    /// chose.
    pub(in crate::entities) fn mob_carry(
        &mut self,
        id: EntityId,
        throw: Option<[f64; 3]>,
        consume: bool,
        take: Option<u128>,
        keep: bool,
    ) {
        if let Some(at) = throw {
            self.mob_throw(id, at);
        }
        if consume {
            self.mob_consume(id, EquipmentSlot::MainHand);
        }
        if let Some(item) = take {
            self.mob_take(id, item);
        }
        if keep {
            self.mob_keep(id);
        }
    }

    /// Takes the loose item `uuid` into the empty main hand of the mob, if it is in reach and
    /// of a type that its own type wants.
    fn mob_take(&mut self, id: EntityId, uuid: u128) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let (world, Some(kind)) = (e.world().clone(), e.kind.info().map(|k| k.name)) else {
            return;
        };
        if self.holds_something(id) || !self.rules_of(&world).bool(MOB_GRIEFING) {
            return;
        }
        let Some((item, stack)) = self.loose_stack(&world, Uuid::from_u128(uuid)) else {
            return;
        };
        let mobs = self
            .chunks
            .get(&world)
            .and_then(|c| c.providers.mobs.as_ref());
        let own = self.entities.all.get(&id);
        let wanted = own
            .zip(mobs)
            .is_some_and(|(e, mobs)| e.wants_among(mobs.wants(kind)).contains(&stack.kind.name));
        if !wanted || !self.items_in_reach(id).contains(&item) {
            return;
        }
        self.keep_in_hand(id, stack);
        self.remove_entity(item);
    }

    /// Whether the mob holds something in its main hand.
    pub(in crate::entities) fn holds_something(&self, id: EntityId) -> bool {
        let gear = self.entities.all.get(&id).and_then(|e| e.gear.as_ref());
        gear.is_some_and(|g| g.get(EquipmentSlot::MainHand).is_some())
    }

    /// Puts `stack` into the main hand of the mob, which drops it when it dies and no
    /// longer despawns.
    pub(in crate::entities) fn keep_in_hand(&mut self, id: EntityId, stack: ItemStack) {
        self.set_gear(id, EquipmentSlot::MainHand, Some(stack));
        self.mob_keep(id);
    }

    /// Makes what the main hand of the mob holds drop for certain.
    fn mob_keep(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let held = e
            .gear
            .as_mut()
            .filter(|g| g.get(EquipmentSlot::MainHand).is_some());
        if let Some(gear) = held {
            gear.chances[index_of(EquipmentSlot::MainHand)] = KEPT_CHANCE;
            // What keeps something stays.
            e.natural = None;
        }
    }

    /// Throws what the main hand of the mob holds towards `at`.
    fn mob_throw(&mut self, id: EntityId, at: [f64; 3]) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let held = e.gear.as_ref().and_then(|g| g.get(EquipmentSlot::MainHand));
        let Some(stack) = held.cloned() else {
            return;
        };
        if !at.iter().all(|v| v.is_finite()) {
            return;
        }
        let eyes = e.living.as_ref().map_or_else(
            || mob_size(e).map_or(0.0, |(_, height)| height),
            |b| f64::from(b.build.eyes[0]),
        );
        let [x, y, z] = e.position;
        let from = [x, y + eyes - 0.3, z];
        let world = e.world().clone();
        let to = [0, 1, 2].map(|i| at[i] - from[i]);
        let length = to.iter().map(|v| v * v).sum::<f64>().sqrt();
        let velocity = if length > 1.0e-4 {
            to.map(|v| v / length * THROW)
        } else {
            [0.0; 3]
        };
        self.empty_hand(id);
        self.spawn_item(&world, from, velocity, stack, THROWN_DELAY);
    }

    /// Uses up one of what a hand of the mob holds.
    pub(in crate::entities) fn mob_consume(&mut self, id: EntityId, slot: EquipmentSlot) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        let held = e.gear.as_ref().and_then(|g| g.get(slot));
        let Some(mut stack) = held.cloned() else {
            return;
        };
        let holder = Holder::Entity(e.uuid);
        if self.flowing() {
            let flow = &mut self.inventories.flow;
            flow.note(holder, Some(&stack.kind.name), Cause::Used);
        }
        stack.count -= 1;
        if stack.count > 0 {
            self.set_gear(id, slot, Some(stack));
        } else if slot == EquipmentSlot::MainHand {
            self.empty_hand(id);
        } else {
            self.set_gear(id, slot, None);
        }
    }

    /// Takes what the main hand holds away, and with it that it drops for certain.
    pub(in crate::entities) fn empty_hand(&mut self, id: EntityId) {
        self.set_gear(id, EquipmentSlot::MainHand, None);
        if let Some(gear) = self.entities.all.get_mut(&id).and_then(|e| e.gear.as_mut()) {
            gear.chances[index_of(EquipmentSlot::MainHand)] = DROP_CHANCE;
        }
    }

    /// Puts on a new mob the gear that the rules of its type give it.
    pub(crate) fn outfit(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        // A plugin's own mob wears what the plugin says.
        let own = e.owner.is_none();
        let Some(kind) = e.kind.info().map(|k| k.name).filter(|_| own) else {
            return;
        };
        let pieces = self.mob_rules(e.world(), kind).gear;
        if pieces.is_empty() {
            return;
        }
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        let mut filled = Vec::new();
        for piece in pieces {
            let slot = slot_of(piece.slot);
            if filled.contains(&slot) || random.next_below(piece.one_in) != 0 {
                continue;
            }
            let table = &self.player_settings.items.table;
            let Some(stack) = table.get(&piece.item).and_then(|k| ItemStack::new(k, 1)) else {
                continue;
            };
            filled.push(slot);
            self.made_flow(&stack, Cause::Loot);
            self.set_gear(id, slot, Some(stack));
        }
    }
}

const fn slot_of(slot: GearSlot) -> EquipmentSlot {
    match slot {
        GearSlot::MainHand => EquipmentSlot::MainHand,
        GearSlot::OffHand => EquipmentSlot::OffHand,
        GearSlot::Feet => EquipmentSlot::Feet,
        GearSlot::Legs => EquipmentSlot::Legs,
        GearSlot::Chest => EquipmentSlot::Chest,
        GearSlot::Head => EquipmentSlot::Head,
    }
}
