//! The memories of vanilla's brain that name the points of interest of a mob, in the NBT that
//! is saved with it. A villager of vanilla reads what this writes, and the other way round.

use orewyn_shared::world::poi::PoiType;

use crate::wire::{Nbt, NbtCompound, encode_to_vec};

/// Every memory whose point holds a ticket for the mob.
pub(crate) const KEYS: [&str; 4] = [
    "minecraft:home",
    "minecraft:job_site",
    "minecraft:meeting_point",
    "minecraft:potential_job_site",
];

/// A block of a world, as a memory names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub dimension: String,
    pub pos: [i32; 3],
}

/// The memory that holds a claimed point of `kind`; `None` for one that takes no claim.
pub(crate) fn key_of(kind: &PoiType) -> Option<&'static str> {
    match kind.name {
        "home" => Some("minecraft:home"),
        "meeting" => Some("minecraft:meeting_point"),
        _ => (kind.max_tickets > 0).then_some("minecraft:job_site"),
    }
}

fn decode(mut nbt: &[u8]) -> NbtCompound {
    NbtCompound::decode_stored(&mut nbt).unwrap_or_default()
}

fn child(of: &NbtCompound, key: &str) -> NbtCompound {
    let child = of.get(key).and_then(Nbt::as_compound);
    child.cloned().unwrap_or_default()
}

/// What the entity of `nbt` remembers under `key`.
pub(crate) fn recall(nbt: &[u8], key: &str) -> Option<Place> {
    let entity = decode(nbt);
    let memory = child(&child(&entity, "Brain"), "memories");
    let value = child(&child(&memory, key), "value");
    let dimension = value.get("dimension")?.as_str()?.to_owned();
    let Nbt::IntArray(pos) = value.get("pos")? else {
        return None;
    };
    let pos = <[i32; 3]>::try_from(pos.as_slice()).ok()?;
    Some(Place { dimension, pos })
}

/// The NBT with `place` under `key`, or without the memory. Every other key stays.
pub(crate) fn remember(nbt: &[u8], key: &str, place: Option<&Place>) -> Vec<u8> {
    let mut entity = decode(nbt);
    let mut brain = child(&entity, "Brain");
    let mut memories = child(&brain, "memories");
    if let Some(place) = place {
        let value = NbtCompound::new()
            .with("dimension", Nbt::String(place.dimension.clone()))
            .with("pos", Nbt::IntArray(place.pos.to_vec()));
        let memory = NbtCompound::new().with("value", Nbt::Compound(value));
        memories.insert(key, Nbt::Compound(memory));
    } else {
        memories.remove(key);
    }
    brain.insert("memories", Nbt::Compound(memories));
    entity.insert("Brain", Nbt::Compound(brain));
    encode_to_vec(&entity)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_memory_is_kept_beside_the_other_keys() {
        let entity = NbtCompound::new().with("Xp", Nbt::Int(3));
        let place = Place {
            dimension: "minecraft:overworld".into(),
            pos: [1, -2, 3],
        };
        let with = remember(&encode_to_vec(&entity), "minecraft:home", Some(&place));
        assert_eq!(recall(&with, "minecraft:home"), Some(place));
        assert_eq!(decode(&with).get("Xp"), Some(&Nbt::Int(3)));
        let without = remember(&with, "minecraft:home", None);
        assert_eq!(recall(&without, "minecraft:home"), None);
    }
}
