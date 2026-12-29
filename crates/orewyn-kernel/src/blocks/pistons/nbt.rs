//! A moving block as its block entity: vanilla's `minecraft:piston`.

use orewyn_shared::nbt;
use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{Moving, Side};
use orewyn_shared::world::tag::{Compound, Tag};

/// The type of the block entity of a moving block.
const PISTON: &str = "minecraft:piston";
/// The key of the block entity that travels with the block. Vanilla reads past it.
const CARRIED: &str = "orewyn:carried";

pub(super) fn carried(nbt: &[u8]) -> Option<Compound> {
    match nbt::read_unnamed(nbt).ok()?.remove(CARRIED) {
        Some(Tag::Compound(carried)) => Some(carried),
        _ => None,
    }
}

pub(super) fn encode(
    registry: &BlockRegistry,
    moving: &Moving,
    carried: Option<Compound>,
) -> Vec<u8> {
    let mut state = Compound::new();
    if let (Some(name), Some(info)) = (
        registry.block_name(moving.state),
        registry.state(moving.state),
    ) {
        state.insert("Name".to_owned(), Tag::String(name.to_owned()));
        let properties: Compound = info
            .pairs()
            .map(|(k, v)| (k.to_owned(), Tag::String(v.to_owned())))
            .collect();
        if !properties.is_empty() {
            state.insert("Properties".to_owned(), Tag::Compound(properties));
        }
    }
    let facing = match moving.facing {
        Side::Down => 0,
        Side::Up => 1,
        Side::North => 2,
        Side::South => 3,
        Side::West => 4,
        Side::East => 5,
    };
    let flag = |v: bool| Tag::Byte(i8::from(v));
    let mut out = Compound::from([
        ("id".to_owned(), Tag::String(PISTON.to_owned())),
        ("blockState".to_owned(), Tag::Compound(state)),
        ("facing".to_owned(), Tag::Byte(facing)),
        ("progress".to_owned(), Tag::Float(moving.previous)),
        ("extending".to_owned(), flag(moving.extending)),
        ("source".to_owned(), flag(moving.source)),
    ]);
    if let Some(carried) = carried {
        out.insert(CARRIED.to_owned(), Tag::Compound(carried));
    }
    nbt::write_unnamed(&out)
}

/// The moving block of a block entity, if it is one.
pub(super) fn decode(registry: &BlockRegistry, nbt: &[u8]) -> Option<Moving> {
    let c = nbt::read_unnamed(nbt).ok()?;
    if c.get("id") != Some(&Tag::String(PISTON.to_owned())) {
        return None;
    }
    let text = |c: &Compound, key: &str| match c.get(key) {
        Some(Tag::String(s)) => Some(s.clone()),
        _ => None,
    };
    let Some(Tag::Compound(state)) = c.get("blockState") else {
        return None;
    };
    let properties: Vec<(&str, &str)> = match state.get("Properties") {
        Some(Tag::Compound(p)) => p
            .iter()
            .filter_map(|(k, v)| match v {
                Tag::String(v) => Some((k.as_str(), v.as_str())),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    let block = registry.state_id(&text(state, "Name")?, &properties)?;
    let number = match c.get("facing") {
        Some(Tag::Byte(n)) => i64::from(*n),
        Some(Tag::Int(n)) => i64::from(*n),
        _ => 0,
    };
    let facing = match number {
        1 => Side::Up,
        2 => Side::North,
        3 => Side::South,
        4 => Side::West,
        5 => Side::East,
        _ => Side::Down,
    };
    let flag = |key: &str| matches!(c.get(key), Some(Tag::Byte(b)) if *b != 0);
    let mut moving = Moving::new(block, facing, flag("extending"), flag("source"));
    if let Some(Tag::Float(progress)) = c.get("progress") {
        // A saved number is not trusted: a block that never arrives would tick for ever.
        let progress = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        (moving.progress, moving.previous) = (progress, progress);
    }
    Some(moving)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests")]

    use super::*;

    fn registry() -> BlockRegistry {
        let air = r#"{"minecraft:air": {"states": [{"id": 0, "default": true}]}}"#;
        BlockRegistry::from_report(air).unwrap()
    }

    fn saved(registry: &BlockRegistry, facing: Tag, progress: f32) -> Option<Moving> {
        let moving = Moving::new(0, Side::East, true, false);
        let mut c = nbt::read_unnamed(&encode(registry, &moving, None)).ok()?;
        c.insert("facing".to_owned(), facing);
        c.insert("progress".to_owned(), Tag::Float(progress));
        decode(registry, &nbt::write_unnamed(&c))
    }

    #[test]
    fn a_saved_moving_block_is_read_as_vanilla_writes_it() {
        let registry = registry();
        let read = saved(&registry, Tag::Byte(5), 0.5).map(|m| (m.facing, m.progress));
        assert_eq!(read, Some((Side::East, 0.5)));
    }

    #[test]
    fn a_hostile_progress_still_arrives() {
        let registry = registry();
        for (given, kept) in [(-1e9, 0.0), (f32::NAN, 0.0), (7.0, 1.0)] {
            let read = saved(&registry, Tag::Byte(1), given).map(|m| m.progress);
            assert_eq!(read, Some(kept));
        }
    }
}
