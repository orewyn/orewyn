//! Vanilla's `RootVehicle`: `Attach`, the UUID of what the player sat on, and `Entity`, the
//! root vehicle with its riders.

use crate::model::RootVehicle;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

const KEY: &str = "RootVehicle";

pub(super) fn read(root: &NbtCompound) -> Option<RootVehicle> {
    let held = root.get(KEY)?.as_compound()?;
    let Some(Nbt::IntArray(parts)) = held.get("Attach") else {
        return None;
    };
    let parts: [i32; 4] = parts.as_slice().try_into().ok()?;
    let mut attach = [0; 16];
    for (out, part) in attach.as_chunks_mut::<4>().0.iter_mut().zip(parts) {
        *out = part.to_be_bytes();
    }
    Some(RootVehicle {
        attach,
        entity: encode_to_vec(held.get("Entity")?.as_compound()?),
    })
}

pub(super) fn write(root: &mut NbtCompound, vehicle: Option<&RootVehicle>) {
    let held = vehicle.and_then(|v| {
        let entity = NbtCompound::decode_stored(&mut v.entity.as_slice()).ok()?;
        let parts = v.attach.as_chunks::<4>().0.iter();
        let attach = parts.map(|p| i32::from_be_bytes(*p)).collect();
        Some(
            NbtCompound::new()
                .with("Attach", Nbt::IntArray(attach))
                .with("Entity", Nbt::Compound(entity)),
        )
    });
    match held {
        Some(held) => root.insert(KEY, Nbt::Compound(held)),
        None => {
            root.remove(KEY);
        }
    }
}
