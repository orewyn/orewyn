//! The block data that a command writes, from its text to a block entity
//! ([ADR-0250](../../../docs/adr/ADR-0250-block-data-in-setblock-and-fill.md)).

use crate::wire::{Decode, Nbt, NbtCompound, encode_to_vec, snbt};

/// The longest text that is read: vanilla's memory budget for NBT from the network.
const MAX_TEXT: usize = 2 * 1024 * 1024;

const TOO_BIG: &str = "Tried to read NBT tag that was too big";

/// A compound in the stored form, within the limits that NBT from the network has.
pub(super) fn from_text(text: &str) -> Result<Vec<u8>, String> {
    if text.len() > MAX_TEXT {
        return Err(TOO_BIG.to_owned());
    }
    let read = snbt::parse(text).map_err(|e| e.to_string())?;
    let out = encode_to_vec(&read);
    // A string that is too long for NBT is cut by `encode`, so it does not read back.
    if NbtCompound::decode(&mut out.as_slice()).ok() != Some(read) {
        return Err(TOO_BIG.to_owned());
    }
    Ok(out)
}

pub(super) fn stored(bytes: &[u8]) -> NbtCompound {
    NbtCompound::decode_stored(&mut &*bytes).unwrap_or_default()
}

/// The block entity of type `kind` that holds `data` and nothing else, as vanilla loads it.
pub(super) fn block_entity(kind: &str, data: &[u8]) -> Vec<u8> {
    let data = stored(data);
    let mut entity = NbtCompound::new().with("id", Nbt::String(kind.to_owned()));
    for (key, value) in data.iter() {
        if !["id", "x", "y", "z"].contains(&key) {
            entity.insert(key, value.clone());
        }
    }
    encode_to_vec(&entity)
}

/// The `TileEntityData` of the falling block entity `nbt`.
pub(super) fn fallen(nbt: &[u8]) -> Option<Vec<u8>> {
    match stored(nbt).get("TileEntityData") {
        Some(data @ Nbt::Compound(_)) => data.as_compound().map(encode_to_vec),
        _ => None,
    }
}

/// Whether a block entity holds all that `data` names.
pub(super) fn matches(block_entity: &[u8], data: &[u8]) -> bool {
    stored(block_entity).holds(&stored(data))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests fail loudly")]

    use super::*;

    fn entity(text: &str) -> Vec<u8> {
        block_entity("minecraft:chest", &from_text(text).unwrap())
    }

    #[test]
    fn the_type_is_the_blocks_and_the_position_is_left_out() {
        let made = stored(&entity("{id:sign,x:1,y:2,z:3,CustomName:a}"));
        assert_eq!(made.get("id"), Some(&Nbt::String("minecraft:chest".into())));
        assert_eq!(made.len(), 2);
    }

    #[test]
    fn a_filter_names_a_part_of_the_data() {
        let chest = entity("{Items:[{Slot:0b,count:2},{Slot:1b,count:3}]}");
        let has = |want: &str| matches(&chest, &from_text(want).unwrap());
        assert!(has("{}"));
        assert!(has("{Items:[{count:3}]}"));
        assert!(!has("{Items:[{count:4}]}"));
        assert!(!has("{Items:[]}"));
        assert!(!has("{Lock:key}"));
    }

    #[test]
    fn a_tag_over_the_limits_is_refused() {
        let long = format!("{{a:\"{}\"}}", "x".repeat(70_000));
        assert_eq!(from_text(&long), Err(TOO_BIG.to_owned()));
        let many = format!("{{a:[{}]}}", "1,".repeat(200_000));
        assert_eq!(from_text(&many), Err(TOO_BIG.to_owned()));
    }
}
