//! `ShoulderEntityLeft` and `ShoulderEntityRight`: the entities on a player's shoulders.

use crate::model::Shoulders;
use crate::wire::{Nbt, NbtCompound, decode_exact, encode_to_vec};

const KEYS: [&str; 2] = ["ShoulderEntityLeft", "ShoulderEntityRight"];

pub(super) fn read(root: &NbtCompound) -> Shoulders {
    KEYS.map(|key| {
        let rider = root.get(key).and_then(Nbt::as_compound)?;
        (rider.get("id").is_some()).then(|| encode_to_vec(rider))
    })
}

pub(super) fn write(root: &mut NbtCompound, shoulders: &Shoulders) {
    for (key, rider) in KEYS.into_iter().zip(shoulders) {
        match rider
            .as_deref()
            .and_then(|r| decode_exact::<NbtCompound>(r).ok())
        {
            Some(rider) => {
                root.insert(key, Nbt::Compound(rider));
            }
            None => {
                root.remove(key);
            }
        }
    }
}
