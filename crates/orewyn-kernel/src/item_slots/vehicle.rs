//! The slots of what is no entity of the store: container carts, chest boats, armor stands
//! and item frames.

use orewyn_shared::world::item_slots as number;
use orewyn_shared::world::{PlacedBody, SavedPlaced};
use uuid::Uuid;

use super::{Owner, SlotStack};
use crate::kernel::boat::Boat;
use crate::kernel::inventory::Holding;
use crate::kernel::minecart::Cart;
use crate::kernel::placed::PlacedEdit;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Fleet;
use crate::model::item::ItemStack;

/// The slot numbers of the equipment of a stand, in its order.
const STAND: [u8; 6] = [
    number::MAIN_HAND,
    number::OFF_HAND,
    number::FEET,
    number::LEGS,
    number::CHEST,
    number::HEAD,
];

impl State {
    pub(super) fn vehicle_or_placed(&self, uuid: Uuid) -> Option<Owner> {
        for (world, chunks) in &self.chunks {
            let cart = chunks.carts.iter().map(|(n, _)| n);
            let cart = cart
                .into_iter()
                .find(|&n| Fleet::<Cart>::uuid(world, n) == uuid)
                .map(Holding::Cart);
            let boat = || {
                let mut boats = chunks.boats.iter().map(|(n, _)| n);
                let found = boats.find(|&n| Fleet::<Boat>::uuid(world, n) == uuid);
                found.map(Holding::Boat)
            };
            if let Some(held) = cart.or_else(boat) {
                return Some(Owner::Vehicle(world.clone(), held));
            }
            if self.placed_by_uuid(world, uuid.into_bytes()).is_some() {
                return Some(Owner::Placed(world.clone()));
            }
        }
        None
    }

    /// The slots of a cart or a boat, with its loot in them, as when a player opens it.
    pub(super) fn cargo_slots(&mut self, world: &str, held: Holding) -> Option<Vec<SlotStack>> {
        let size = self.vehicle_kind(world, held)?.entity()?.1;
        self.unpack_vehicle_loot(world, held);
        let slots = self.held_slots(world, held, usize::from(size));
        Some((number::CONTAINER_0..).zip(slots).collect())
    }

    pub(super) fn set_cargo_slot(
        &mut self,
        world: &str,
        held: Holding,
        slot: u8,
        stack: Option<ItemStack>,
    ) {
        let Some(slots) = self.cargo_slots(world, held) else {
            return;
        };
        let mut slots: Vec<_> = slots.into_iter().map(|s| s.1).collect();
        if let Some(held) = slots.get_mut(usize::from(slot - number::CONTAINER_0)) {
            *held = stack;
        }
        self.keep_held_slots(world, held, slots, None);
    }

    pub(super) fn placed_slots(&self, world: &str, uuid: Uuid) -> Option<Vec<SlotStack>> {
        let placed = self.placed_by_uuid(world, uuid.into_bytes())?;
        let items = &self.inventories.data;
        let stack = |nbt: &[u8]| {
            let format = items.format.as_ref().filter(|_| !nbt.is_empty())?;
            format.read_stack(&items.table, nbt)
        };
        match &placed.body {
            PlacedBody::Stand(stand) => {
                let worn = stand.equipment.iter().map(|nbt| stack(nbt));
                Some(STAND.into_iter().zip(worn).collect())
            }
            PlacedBody::Frame(frame) => Some(vec![(number::CONTAINER_0, stack(&frame.item))]),
            PlacedBody::Painting { .. } | PlacedBody::Crystal { .. } => None,
        }
    }

    pub(super) fn set_placed_slot(
        &mut self,
        world: &str,
        uuid: Uuid,
        slot: u8,
        stack: Option<ItemStack>,
    ) {
        let Some(SavedPlaced { body, .. }) = self.placed_by_uuid(world, uuid.into_bytes()) else {
            return;
        };
        let change = match body {
            PlacedBody::Frame(frame) => PlacedEdit::Frame(stack.map(Box::new), frame.turn),
            _ => match STAND.iter().position(|&n| n == slot) {
                Some(at) => PlacedEdit::Dress(vec![(at, stack)]),
                None => return,
            },
        };
        self.edit_placed(world, uuid, &change);
    }
}
