//! What plugins read of placed entities, carts and boats, and what they change of them.

use std::collections::BTreeMap;

use orewyn_shared::world::{PlacedBody, SavedPlaced};
use uuid::Uuid;

use crate::kernel::boat::Boat;
use crate::kernel::minecart::Cart;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Fleet;
use crate::kernel::worlds::Seen;
use crate::model::item::ItemStack;

/// One change of a placed entity, as a plugin asks it.
#[derive(Debug, Clone, PartialEq)]
pub enum PlacedEdit {
    /// Turns a stand to `[yaw, pitch]`.
    Turn([f32; 2]),
    /// Sets these slots of the equipment of a stand; `None` empties one.
    Dress(Vec<(usize, Option<ItemStack>)>),
    /// Puts a stack into a frame, or empties it, turned by these eighths.
    Frame(Option<Box<ItemStack>>, u8),
    /// Takes away any placed entity, without drops.
    Remove,
}

fn seen(placed: &SavedPlaced) -> Seen {
    let (turn, stacks) = match &placed.body {
        PlacedBody::Stand(s) => (0, (0..).zip(s.equipment.iter().cloned()).collect()),
        PlacedBody::Frame(f) => (f.turn, vec![(0, f.item.clone())]),
        PlacedBody::Painting { .. } | PlacedBody::Crystal { .. } | PlacedBody::Cushion { .. } => {
            (0, Vec::new())
        }
    };
    let color = match placed.body {
        PlacedBody::Cushion { color } => Some(color),
        _ => None,
    };
    Seen {
        uuid: u128::from_be_bytes(placed.uuid),
        kind: super::kind(&placed.body),
        position: placed.position.into(),
        rotation: placed.rotation.into(),
        turn,
        stacks,
        color,
    }
}

/// A cart or a boat.
fn vehicle(uuid: Uuid, kind: &'static str, position: [f64; 3], rotation: [f32; 2]) -> Seen {
    Seen {
        uuid: uuid.as_u128(),
        kind: kind.trim_start_matches("minecraft:"),
        position,
        rotation,
        turn: 0,
        stacks: Vec::new(),
        color: None,
    }
}

impl State {
    /// Publishes what plugins read of placed entities, carts and boats in the next tick.
    pub(crate) fn publish_placed(&mut self) {
        if !self.worlds.wants::<Seen>() {
            return;
        }
        // ponytail: copies every placed entity, cart and boat of the loaded chunks each tick while a
        // plugin imports `placed`; keep the map as they change once a profile shows it.
        let mut worlds = BTreeMap::new();
        for (world, chunks) in &self.chunks {
            let mut all: Vec<Seen> = chunks
                .placed_chunks()
                .flat_map(|c| c.placed.iter().flatten().map(seen).collect::<Vec<_>>())
                .collect();
            all.extend(chunks.carts.iter().map(|(number, cart)| {
                let uuid = Fleet::<Cart>::uuid(world, number);
                let rotation = [cart.yaw, cart.pitch];
                vehicle(uuid, cart.kind.id(), cart.position, rotation)
            }));
            all.extend(chunks.boats.iter().map(|(number, boat)| {
                let uuid = Fleet::<Boat>::uuid(world, number);
                let rotation = [boat.yaw, boat.pitch];
                vehicle(uuid, boat.kind.id(), boat.position, rotation)
            }));
            worlds.insert(world.clone(), all);
        }
        self.worlds.publish(worlds);
    }

    /// Applies what a plugin asked, if the entity is still there.
    pub(crate) fn edit_placed(&mut self, world: &str, uuid: Uuid, change: &PlacedEdit) {
        let Some(mut placed) = self.placed_by_uuid(world, uuid.into_bytes()) else {
            return;
        };
        match (change, &mut placed.body) {
            (PlacedEdit::Remove, _) => {
                let [x, _, z] = <[f64; 3]>::from(placed.position);
                let at = crate::kernel::chunks::chunk_of(x, z);
                if let Some(chunks) = self.chunks.get_mut(world) {
                    chunks.remove_placed(at, placed.uuid);
                }
            }
            (PlacedEdit::Turn(rotation), PlacedBody::Stand(_)) => {
                placed.rotation = (*rotation).into();
                self.keep_placed(world, placed);
            }
            (PlacedEdit::Dress(slots), PlacedBody::Stand(_)) => {
                self.redress_stand(world, placed, slots);
            }
            (PlacedEdit::Frame(stack, turn), PlacedBody::Frame(frame)) => {
                let mut frame = frame.clone();
                let Some(format) = self.inventories.data.format.as_ref() else {
                    return;
                };
                let Some((item, nbt)) = format.fill_frame(&placed.nbt, stack.as_deref(), *turn)
                else {
                    return;
                };
                (frame.item, frame.turn) = (item, *turn);
                placed.nbt = nbt;
                placed.body = PlacedBody::Frame(frame.clone());
                self.keep_placed(world, placed);
                self.frame_changed(world, uuid.into_bytes(), &frame);
            }
            _ => {}
        }
    }

    fn redress_stand(
        &mut self,
        world: &str,
        mut placed: SavedPlaced,
        slots: &[(usize, Option<ItemStack>)],
    ) {
        let PlacedBody::Stand(stand) = &mut placed.body else {
            return;
        };
        let Some(format) = self.inventories.data.format.as_ref() else {
            return;
        };
        let mut worn = Vec::new();
        for (at, stack) in slots {
            let dressed = format.dress_stand(&placed.nbt, *at, stack.as_ref(), false);
            let (Some((item, nbt)), Some(place)) = (dressed, stand.equipment.get_mut(*at)) else {
                continue;
            };
            place.clone_from(&item);
            placed.nbt = nbt;
            worn.push((*at, item));
        }
        let uuid = placed.uuid;
        self.keep_placed(world, placed);
        for (at, item) in worn {
            self.stand_dressed(world, uuid, at, &item);
        }
    }
}
