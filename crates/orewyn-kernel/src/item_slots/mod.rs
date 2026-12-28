//! The slots that `/item` names, of one entity at a time (`host:inventory`,
//! [ADR-0758](../../../../docs/adr/ADR-0758-plugins-reach-every-item-slot.md)): players, mobs,
//! item entities, carts, boats, stands and frames. The slots are numbered as
//! `orewyn_shared::world::item_slots` says.

mod mob;
mod player;
mod vehicle;

use uuid::Uuid;

use crate::kernel::inventory::Holding;
use crate::kernel::item_flow::{Cause, Holder};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::{Op, Sender, Worlds};
use crate::model::HostReply;
use crate::model::item::ItemStack;
use orewyn_contracts::logs::{self, Quote};
use orewyn_shared::world::item_stacks::{self, Entry, Stack};

/// The sender of the answer of a read.
const SENDER: &str = "host:inventory";

/// What one slot gets, or `None` to empty it.
type SlotStack = (u8, Option<ItemStack>);

/// One call of a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SlotsCall {
    pub plugin: String,
    /// The number of the answer of a read; 0 for a change.
    pub ticket: u64,
    pub entity: Uuid,
    /// `None` reads every slot.
    pub write: Option<SlotStack>,
}

impl SlotsCall {
    /// The component bytes of the stack that it writes.
    pub(crate) fn component_bytes(&self) -> usize {
        let stack = self.write.as_ref().and_then(|w| w.1.as_ref());
        stack.map_or(0, |s| s.components.len())
    }
}

/// What has the slots of an entity.
pub(crate) enum Owner {
    Player(EntityId),
    Mob(EntityId),
    Loose(EntityId),
    /// A container cart or a chest boat of a world.
    Vehicle(String, Holding),
    /// An armor stand or an item frame of a world.
    Placed(String),
}

impl Worlds {
    /// Asks for every slot of an entity, at the end of the tick; returns the number of the
    /// answer.
    ///
    /// # Errors
    ///
    /// The queue of this tick cannot take it.
    pub fn read_item_slots(&self, by: &Sender<'_>, entity: Uuid) -> Result<u64, String> {
        let ticket = self.reply_ticket(by)?;
        let call = SlotsCall {
            plugin: by.plugin.to_owned(),
            ticket,
            entity,
            write: None,
        };
        // Counts with the changes of a tick, which bounds what one plugin asks.
        self.push_items(by, Op::ItemSlots(Box::new(call)))?;
        Ok(ticket)
    }

    /// Asks to set one slot of an entity, at the end of the tick.
    ///
    /// # Errors
    ///
    /// Too many changes in one tick.
    pub fn set_item_slot(
        &self,
        by: &Sender<'_>,
        entity: Uuid,
        slot: u8,
        stack: Option<ItemStack>,
    ) -> Result<(), String> {
        let call = SlotsCall {
            plugin: by.plugin.to_owned(),
            ticket: 0,
            entity,
            write: Some((slot, stack)),
        };
        self.push_items(by, Op::ItemSlots(Box::new(call)))
    }
}

/// The answer of a read: 0 and an entry for each slot, or 1 and why there is none.
fn answer(slots: Result<Vec<SlotStack>, String>) -> Vec<u8> {
    let slots = match slots {
        Ok(slots) => slots,
        Err(why) => return [&[1], why.as_bytes()].concat(),
    };
    let mut out = vec![0];
    for (slot, stack) in &slots {
        let stack = stack.as_ref().map(|s| Stack {
            count: s.count,
            item: &s.kind.name,
            damage: s.damage,
            components: &s.components,
        });
        item_stacks::write(&mut out, &Entry { slot: *slot, stack });
    }
    out
}

impl State {
    /// Runs a call: a read is answered, a change that cannot be made is logged.
    pub(crate) fn item_slots_call(&mut self, call: SlotsCall) {
        let owner = self.slot_owner(call.entity);
        let slots = owner.and_then(|owner| Some((self.slots_of(call.entity, &owner)?, owner)));
        let slots = slots.ok_or_else(|| format!("no entity {} with item slots", call.entity));
        let Some((slot, stack)) = call.write else {
            let bytes = answer(slots.map(|(slots, _)| slots));
            let reply = HostReply {
                plugin: call.plugin,
                ticket: call.ticket,
                bytes,
            };
            self.host_reply(SENDER, reply);
            return;
        };
        let done = slots.and_then(|(slots, owner)| {
            if !slots.iter().any(|(n, _)| *n == slot) {
                return Err("the entity has no such slot".to_owned());
            }
            self.set_slot_of(call.entity, &owner, slot, stack)
        });
        if let Err(why) = done
            && logs::admits(&call.plugin, Quote::Refusal)
        {
            tracing::warn!(
                plugin.id = %call.plugin,
                exception.message = %logs::cut(&why),
                "a change of an item slot was refused"
            );
        }
    }

    pub(crate) fn slot_owner(&self, uuid: Uuid) -> Option<Owner> {
        if let Some(&player) = self.players.get(&uuid) {
            return self
                .clients
                .contains_key(&player)
                .then_some(Owner::Player(player));
        }
        if let Some(id) = self.any_by_uuid(uuid) {
            let loose = self.entities.all.get(&id)?.loose.is_some();
            return Some(if loose {
                Owner::Loose(id)
            } else {
                Owner::Mob(id)
            });
        }
        self.vehicle_or_placed(uuid)
    }

    /// Every slot that the entity has, with what is in it.
    fn slots_of(&mut self, uuid: Uuid, owner: &Owner) -> Option<Vec<SlotStack>> {
        match owner {
            Owner::Player(id) => Some(self.player_slots(*id)),
            Owner::Mob(id) => self.mob_slots(*id),
            Owner::Loose(id) => self.loose_slots(*id),
            Owner::Vehicle(world, held) => self.cargo_slots(world, *held),
            Owner::Placed(world) => self.placed_slots(world, uuid),
        }
    }

    fn set_slot_of(
        &mut self,
        uuid: Uuid,
        owner: &Owner,
        slot: u8,
        stack: Option<ItemStack>,
    ) -> Result<(), String> {
        if self.flowing() {
            let holder = match owner {
                Owner::Player(_) => Holder::Player(uuid),
                _ => Holder::Entity(uuid),
            };
            self.inventories.flow.note(holder, None, Cause::Plugin);
        }
        match owner {
            Owner::Player(id) => self.set_player_slot(*id, slot, stack),
            Owner::Mob(id) => self.set_mob_slot(*id, slot, stack),
            Owner::Loose(id) => {
                match stack {
                    Some(stack) => self.set_loose_stack(*id, stack),
                    // As vanilla: an item entity that holds nothing goes.
                    None => self.remove_entity(*id),
                }
                Ok(())
            }
            Owner::Vehicle(world, held) => {
                self.set_cargo_slot(world, *held, slot, stack);
                Ok(())
            }
            Owner::Placed(world) => {
                self.set_placed_slot(world, uuid, slot, stack);
                Ok(())
            }
        }
    }
}
