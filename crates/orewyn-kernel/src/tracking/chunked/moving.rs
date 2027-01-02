//! Moves a minecart, boat or placed entity, as a teleport or a vehicle does.

use crate::kernel::blocks::sweeps::Mover;
use orewyn_shared::world::PlacedBody;

use super::Home;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{block_of, chunk_at};

impl State {
    /// Puts one at `position` in its own world, turned to `rotation` if one is given, and at
    /// rest. It stays where it is when the chunk there is not loaded. Returns whether it is
    /// there.
    pub(crate) fn move_chunked(
        &mut self,
        id: EntityId,
        position: [f64; 3],
        rotation: Option<[f32; 2]>,
    ) -> bool {
        let Some((world, home)) = self.home(id) else {
            return false;
        };
        let placed = match home {
            Home::Placed(uuid) => self.placed_by_uuid(&world, uuid),
            Home::Cart(_) | Home::Boat(_) | Home::Fall(_) => None,
        };
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return false;
        };
        let to = chunk_at(position);
        if chunks.full(to).is_none() {
            return false;
        }
        match home {
            // Nothing but its data moves what is in the air.
            Home::Fall(_) => return false,
            Home::Cart(number) => {
                let Some(mut cart) = chunks.carts.take(number) else {
                    return false;
                };
                let from = chunk_at(cart.position);
                let before = cart.saved_bits();
                let [yaw, pitch] = rotation.unwrap_or([cart.yaw, cart.pitch]);
                (cart.position, cart.velocity) = (position, [0.0; 3]);
                chunks.live.swept.remove(&Mover::Cart(number));
                (cart.yaw, cart.pitch) = (yaw, pitch);
                let moved = cart.saved_bits() != before;
                chunks.carts.put(number, cart);
                if moved {
                    chunks.touch(from);
                    chunks.touch(to);
                }
            }
            Home::Boat(number) => {
                let Some(mut boat) = chunks.boats.take(number) else {
                    return false;
                };
                let from = chunk_at(boat.position);
                let before = boat.saved_bits();
                let [yaw, pitch] = rotation.unwrap_or([boat.yaw, boat.pitch]);
                (boat.position, boat.velocity) = (position, [0.0; 3]);
                boat.felt = None;
                (boat.yaw, boat.pitch) = (yaw, pitch);
                let moved = boat.saved_bits() != before;
                chunks.boats.put(number, boat);
                if moved {
                    chunks.touch(from);
                    chunks.touch(to);
                }
            }
            Home::Placed(_) => {
                let Some(mut placed) = placed else {
                    return false;
                };
                let from = chunk_at(placed.position.into());
                let rotation = rotation.unwrap_or_else(|| placed.rotation.into());
                let turn = |r: [f32; 2]| r.map(f32::to_bits);
                let still = <[f64; 3]>::from(placed.position).map(f64::to_bits)
                    == position.map(f64::to_bits)
                    && turn(placed.rotation.into()) == turn(rotation);
                if still {
                    return true;
                }
                (placed.position, placed.rotation) = (position.into(), rotation.into());
                match &mut placed.body {
                    PlacedBody::Frame(frame) => frame.block = block_of(position).into(),
                    PlacedBody::Painting { block, .. } => *block = block_of(position).into(),
                    PlacedBody::Stand(_)
                    | PlacedBody::Crystal { .. }
                    | PlacedBody::Cushion { .. } => {}
                }
                if from == to {
                    chunks.update_placed(placed);
                } else {
                    chunks.remove_placed(from, placed.uuid);
                    chunks.add_placed(placed);
                }
            }
        }
        true
    }
}
