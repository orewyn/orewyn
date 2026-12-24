//! The block data that a command writes, from its text to a block entity
//! ([ADR 0694](../../../../docs/adr/0694-block-data-in-setblock-and-fill.md)).

use crate::protocol::{Decode, Encode, Nbt, NbtCompound, snbt};

/// The longest text that is read: vanilla's memory budget for NBT from the network.
const MAX_TEXT: usize = 2 * 1024 * 1024;

const TOO_BIG: &str = "Tried to read NBT tag that was too big";

/// A compound in the stored form, within the limits that NBT from the network has.
pub(super) fn from_text(text: &str) -> Result<Vec<u8>, String> {
    if text.len() > MAX_TEXT {
        return Err(TOO_BIG.to_owned());
    }
    let read = snbt::parse(text).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    read.encode(&mut out);
    // A string that is too long for NBT is cut by `encode`, so it does not read back.
    if NbtCompound::decode(&mut out.as_slice()).ok() != Some(read) {
        return Err(TOO_BIG.to_owned());
    }
    Ok(out)
}

fn stored(bytes: &[u8]) -> NbtCompound {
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
    let mut out = Vec::new();
    entity.encode(&mut out);
    out
}

/// Vanilla's `NbtUtils.compareNbt` with partial lists: every key of `want` matches, every
/// item of a list matches some item, and an empty list matches only an empty list.
fn holds(have: &Nbt, want: &Nbt) -> bool {
    match (have, want) {
        (Nbt::Compound(have), Nbt::Compound(want)) => compound_holds(have, want),
        (Nbt::List(have), Nbt::List(want)) if want.items().is_empty() => have.items().is_empty(),
        (Nbt::List(have), Nbt::List(want)) => want
            .items()
            .iter()
            .all(|w| have.items().iter().any(|h| holds(h, w))),
        _ => have == want,
    }
}

fn compound_holds(have: &NbtCompound, want: &NbtCompound) -> bool {
    want.iter()
        .all(|(key, want)| have.get(key).is_some_and(|have| holds(have, want)))
}

/// Whether a block entity holds all that `data` names.
pub(super) fn matches(block_entity: &[u8], data: &[u8]) -> bool {
    compound_holds(&stored(block_entity), &stored(data))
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
        assert_eq!(made.iter().count(), 2);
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
