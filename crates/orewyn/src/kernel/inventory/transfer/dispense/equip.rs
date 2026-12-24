//! What a dispenser puts on an armour stand, as vanilla's `equipment` behaviour does.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{PlacedBody, Stand};

use super::super::Store;
use super::super::occupied::{STAND, block_box};
use crate::model::item::{Equip, ItemStack};

/// The width and height of a stand with `flags`: a marker is a point.
fn size(flags: u8) -> (f64, f64) {
    let (width, height) = STAND;
    match flags {
        f if f & Stand::MARKER != 0 => (0.0, 0.0),
        f if f & Stand::SMALL != 0 => (width / 2.0, height / 2.0),
        _ => (width, height),
    }
}

/// Where an item is in the equipment of a stand: main hand, off hand, feet, legs, chest,
/// head.
const fn index(equip: Equip) -> usize {
    match equip {
        Equip::OffHand => 1,
        Equip::Feet => 2,
        Equip::Legs => 3,
        Equip::Chest => 4,
        Equip::Head => 5,
    }
}

/// Puts one of `stack` on the first armour stand in the block at `pos` that has the slot
/// free. Returns whether one did.
///
/// `ponytail:` mobs take nothing. Upgrade path: the equipment of mobs (issue 680).
pub(in super::super) fn dress_stand<S: Store + ?Sized>(
    store: &mut S,
    pos: Pos,
    stack: &ItemStack,
) -> bool {
    let Some(equip) = stack.kind.equip else {
        return false;
    };
    let slot = index(equip);
    let items = store.items();
    let (Some(format), Some(chunks)) = (&items.format, store.chunks()) else {
        return false;
    };
    let block = block_box(pos);
    let one = ItemStack {
        count: 1,
        ..stack.clone()
    };
    for mut entity in chunks.placed_near(pos) {
        let PlacedBody::Stand(stand) = &mut entity.body else {
            continue;
        };
        let (width, height) = size(stand.flags);
        // A hand is shut on a stand without arms.
        let shut = equip == Equip::OffHand && stand.flags & Stand::ARMS == 0;
        let there = Aabb::of_entity(entity.position, width, height).intersects(&block);
        if shut || !there || !stand.equipment.get(slot).is_some_and(Vec::is_empty) {
            continue;
        }
        let Some((worn, nbt)) = format.dress_stand(&entity.nbt, slot, &one) else {
            continue;
        };
        if let Some(place) = stand.equipment.get_mut(slot) {
            place.clone_from(&worn);
        }
        let (uuid, at) = (entity.uuid, entity.position);
        entity.nbt = nbt;
        chunks.update_placed(entity);
        store.dressed(uuid, slot, &worn);
        if let Some(sound) = &stack.kind.equip_sound {
            store.equip_sound(at, sound, false);
        }
        return true;
    }
    false
}
