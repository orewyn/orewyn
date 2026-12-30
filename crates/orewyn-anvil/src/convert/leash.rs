//! Vanilla's `leash`: the fence block of a knot, or the UUID of the entity that holds it.

use orewyn_shared::world::SavedLeash;

use super::entities::compound::LEASH;
use crate::tag::uuid_ints;
use crate::wire::{Nbt, NbtCompound};

const HOLDER: &str = "UUID";

pub(super) fn read(nbt: &NbtCompound) -> Option<SavedLeash> {
    match nbt.get(LEASH)? {
        Nbt::IntArray(pos) => {
            let pos: [i32; 3] = pos.as_slice().try_into().ok()?;
            Some(SavedLeash::Fence(pos.into()))
        }
        Nbt::Compound(c) => {
            let Some(Nbt::IntArray(ints)) = c.get(HOLDER) else {
                return None;
            };
            let ints: [i32; 4] = ints.as_slice().try_into().ok()?;
            let mut uuid = [0; 16];
            for (out, part) in uuid.as_chunks_mut::<4>().0.iter_mut().zip(ints) {
                *out = part.to_be_bytes();
            }
            Some(SavedLeash::Entity(uuid))
        }
        _ => None,
    }
}

/// Writes `leash`. What was read as a leash goes once it is off; another form stays.
pub(super) fn write(out: &mut NbtCompound, leash: Option<SavedLeash>) {
    match leash {
        Some(SavedLeash::Fence(pos)) => {
            out.insert(LEASH, Nbt::IntArray(<[i32; 3]>::from(pos).to_vec()));
        }
        Some(SavedLeash::Entity(uuid)) => {
            let holder =
                NbtCompound::default().with(HOLDER, Nbt::IntArray(uuid_ints(uuid).to_vec()));
            out.insert(LEASH, Nbt::Compound(holder));
        }
        None if read(out).is_some() => {
            out.remove(LEASH);
        }
        None => {}
    }
}
