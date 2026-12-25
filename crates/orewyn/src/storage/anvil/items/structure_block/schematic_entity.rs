//! An entity of a plugin's schematic, made into one that the reader of chunk data takes.

use crate::model::{MAX_RIDER_DEPTH, SchematicEntity, StructureEntity};
use crate::wire::{Nbt, NbtCompound, NbtList, encode_to_vec};

/// What only this server keeps on an entity: its owner and components, and what plugins stored.
const OWN_KEYS: [&str; 3] = ["orewyn", "orewyn:data", MARK];
/// Which plugin placed it with which tag. An unknown key, so it is written back as it was.
///
/// `ponytail:` a structure block that saves a marked entity keeps the mark on its copies.
/// Upgrade path: strip it where a structure collects its entities.
const MARK: &str = "orewyn:restored";
/// How far the block that a hanging entity names may be from where it is. A painting is at
/// most 4 blocks a side.
const HANG: i64 = 4;

pub(super) fn marked(mut nbt: &[u8], mark: &str) -> bool {
    let nbt = NbtCompound::decode_stored(&mut nbt).ok();
    nbt.is_some_and(|n| n.get(MARK).and_then(Nbt::as_str) == Some(mark))
}

pub(super) fn read(
    entity: &SchematicEntity,
    mark: Option<&str>,
) -> Option<(StructureEntity, usize)> {
    let mut nbt = NbtCompound::decode_stored(&mut entity.data.as_slice()).ok()?;
    let count = strip(&mut nbt, mark, 0)?;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a block coordinate; saturates"
    )]
    let floor = entity.pos.map(|v| v.floor() as i32);
    let near = |b: &[i32; 3]| (0..3).all(|i| (i64::from(b[i]) - i64::from(floor[i])).abs() <= HANG);
    // Another program may write the block of the world that it copied from.
    let block = match nbt.get("block_pos") {
        Some(Nbt::IntArray(v)) => <[i32; 3]>::try_from(v.as_slice()).ok().filter(near),
        _ => None,
    };
    let block = block.unwrap_or(floor);
    nbt.insert("id", Nbt::String(entity.id.clone()));
    let pos = NbtList::new(entity.pos.map(Nbt::Double).into()).ok()?;
    nbt.insert("Pos", Nbt::List(pos));
    let nbt = encode_to_vec(&nbt);
    Some((StructureEntity { block, nbt }, count))
}

/// Takes the server's own keys off the entity and its riders, notes `mark` on each, and
/// counts them.
fn strip(nbt: &mut NbtCompound, mark: Option<&str>, depth: usize) -> Option<usize> {
    if depth > MAX_RIDER_DEPTH {
        return None;
    }
    for key in OWN_KEYS {
        nbt.remove(key);
    }
    if let Some(mark) = mark {
        nbt.insert(MARK, Nbt::String(mark.to_owned()));
    }
    let Some(Nbt::List(list)) = nbt.remove("Passengers") else {
        return Some(1);
    };
    let mut count = 1;
    let mut riders = Vec::new();
    for item in list.items() {
        let mut rider = item.as_compound()?.clone();
        count += strip(&mut rider, mark, depth + 1)?;
        riders.push(Nbt::Compound(rider));
    }
    nbt.insert("Passengers", Nbt::List(NbtList::new(riders).ok()?));
    Some(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity(data: &NbtCompound) -> SchematicEntity {
        SchematicEntity {
            pos: [1.5, 2.0, -0.5],
            id: "minecraft:item_frame".to_owned(),
            data: encode_to_vec(data),
        }
    }

    fn stacked(depth: usize) -> NbtCompound {
        let nbt = NbtCompound::default()
            .with("orewyn", Nbt::Compound(NbtCompound::default()))
            .with("orewyn:data", Nbt::Compound(NbtCompound::default()));
        if depth == 0 {
            return nbt;
        }
        let riders = NbtList::new(vec![Nbt::Compound(stacked(depth - 1))]).unwrap_or_default();
        nbt.with("Passengers", Nbt::List(riders))
    }

    #[test]
    fn its_own_keys_go_riders_are_counted_and_a_tall_stack_is_refused() {
        let read_back = read(&entity(&stacked(MAX_RIDER_DEPTH)), None);
        let (read_back, count) = read_back.unwrap_or_else(|| panic!("not read"));
        assert_eq!(count, MAX_RIDER_DEPTH + 1);
        assert!(!read_back.nbt.windows(6).any(|w| w == b"orewyn"));
        assert!(read(&entity(&stacked(MAX_RIDER_DEPTH + 1)), None).is_none());
    }

    #[test]
    fn a_mark_is_noted_on_each_and_replaces_one_that_the_data_holds() {
        let data = stacked(1).with(MARK, Nbt::String("old".to_owned()));
        let Some((read, _)) = read(&entity(&data), Some("7 test:a")) else {
            panic!("not read");
        };
        assert!(marked(&read.nbt, "7 test:a"));
        assert!(!marked(&read.nbt, "7 test:b"));
        let noted = read.nbt.windows(8).filter(|w| w == b"7 test:a");
        assert_eq!(noted.count(), 2);
    }

    #[test]
    fn a_hanging_entity_is_in_the_block_that_it_names_when_that_is_near() {
        let block = |named: [i32; 3]| {
            let data = NbtCompound::default().with("block_pos", Nbt::IntArray(named.into()));
            read(&entity(&data), None).map(|(e, _)| e.block)
        };
        assert_eq!(block([1, 3, -1]), Some([1, 3, -1]));
        assert_eq!(block([i32::MAX, 0, 0]), Some([1, 2, -1]));
    }
}
