//! What `host:entities/any` does to a minecart, boat or placed entity
//! ([ADR-2769](../../../../../docs/adr/ADR-2769-acts-and-tags-reach-chunk-entities.md)).

use super::Home;
use crate::kernel::entities::Act;
use crate::kernel::placed::PlacedEdit;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{Fleet, Vehicle, chunk_at};
use crate::model::item::index_of;
use crate::model::{BodyChange, Hand, SwingAnimation};
use orewyn_shared::world::PlacedBody;

impl State {
    /// An act that only a player or a mob can take does nothing.
    pub(crate) fn apply_chunked_act(&mut self, id: EntityId, act: Act) {
        match act {
            Act::Place {
                world,
                position,
                rotation,
            } => {
                // `ponytail:` it stays in its world, as a cart or boat is another entity in
                // another one. Upgrade path: a saved UUID for carts and boats.
                let own = self.home(id).map(|(own, _)| own);
                if world.is_none_or(|w| Some(w) == own) {
                    self.move_chunked(id, position, Some(rotation));
                }
            }
            Act::Turn(rotation) => {
                if let Some(chunked) = self.chunked(id) {
                    self.move_chunked(id, chunked.position, Some(rotation));
                }
            }
            Act::Remove | Act::Kill => self.remove_chunked(id),
            Act::Body(BodyChange::Velocity(velocity)) => self.push_chunked(id, velocity),
            Act::Equip(slots) => {
                if let Some((world, Home::Placed(uuid))) = self.home(id) {
                    let slots = slots.into_iter();
                    let slots = slots.map(|(slot, stack)| (index_of(slot), stack));
                    let edit = PlacedEdit::Dress(slots.collect());
                    self.edit_placed(&world, uuid::Uuid::from_bytes(uuid), &edit);
                }
            }
            Act::Mount(vehicle) => self.mount_any(id, vehicle),
            Act::Dismount => self.unmount(id),
            Act::Swing { hand, animation } => self.swing_stand(id, hand, animation),
            Act::Tag { tag, add } => {
                self.tag_chunked(id, &tag, add);
            }
            // What has health, effects or attributes.
            Act::Body(_) | Act::Strike { .. } | Act::Leash { .. } => {}
        }
    }

    /// Armour stands are the only living things among them.
    fn swing_stand(&mut self, id: EntityId, hand: Hand, animation: SwingAnimation) {
        let Some((world, Home::Placed(uuid))) = self.home(id) else {
            return;
        };
        let stand = self.placed_by_uuid(&world, uuid);
        if stand.is_some_and(|s| matches!(s.body, PlacedBody::Stand(_))) {
            self.show_swing(id, hand, animation);
        }
    }

    /// Takes one away with all that it holds, without drops.
    fn remove_chunked(&mut self, id: EntityId) {
        let Some((world, home)) = self.home(id) else {
            return;
        };
        if let Home::Placed(uuid) = home {
            let uuid = uuid::Uuid::from_bytes(uuid);
            return self.edit_placed(&world, uuid, &PlacedEdit::Remove);
        }
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return;
        };
        let at = match home {
            Home::Cart(number) => chunks.carts.take(number).map(|c| c.position),
            Home::Boat(number) => chunks.boats.take(number).map(|b| b.position),
            Home::Placed(_) | Home::Fall(_) => None,
        };
        if let Some(at) = at {
            chunks.touch(chunk_at(at));
        }
    }

    /// Gives a minecart or boat a velocity. What is placed stays where it is.
    fn push_chunked(&mut self, id: EntityId, velocity: [f64; 3]) {
        fn push<V: Vehicle>(
            fleet: &mut Fleet<V>,
            number: u64,
            set: impl FnOnce(&mut V),
        ) -> Option<[f64; 3]> {
            let vehicle = fleet.get_mut(number)?;
            set(vehicle);
            Some(vehicle.position())
        }
        let Some((world, home)) = self.home(id) else {
            return;
        };
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return;
        };
        let at = match home {
            Home::Cart(n) => push(&mut chunks.carts, n, |c| c.velocity = velocity),
            Home::Boat(n) => push(&mut chunks.boats, n, |b| b.velocity = velocity),
            Home::Placed(_) | Home::Fall(_) => None,
        };
        if let Some(at) = at {
            chunks.touch(chunk_at(at));
        }
    }
}
