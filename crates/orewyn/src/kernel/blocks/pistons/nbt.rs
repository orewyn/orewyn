//! A moving block as its block entity: vanilla's `minecraft:piston`.

use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{Moving, Side};
use orewyn_shared::world::tag::{Compound, Tag, binary};

/// The type of the block entity of a moving block.
const PISTON: &str = "minecraft:piston";

pub(super) fn encode(registry: &BlockRegistry, moving: &Moving) -> Vec<u8> {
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
    binary::write(&Compound::from([
        ("id".to_owned(), Tag::String(PISTON.to_owned())),
        ("blockState".to_owned(), Tag::Compound(state)),
        ("facing".to_owned(), Tag::Int(facing)),
        ("progress".to_owned(), Tag::Float(moving.previous)),
        ("extending".to_owned(), flag(moving.extending)),
        ("source".to_owned(), flag(moving.source)),
    ]))
}

/// The moving block of a block entity, if it is one.
pub(super) fn decode(registry: &BlockRegistry, nbt: &[u8]) -> Option<Moving> {
    let c = binary::read(nbt).ok()?;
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
    let facing = match c.get("facing") {
        Some(Tag::Int(1)) => Side::Up,
        Some(Tag::Int(2)) => Side::North,
        Some(Tag::Int(3)) => Side::South,
        Some(Tag::Int(4)) => Side::West,
        Some(Tag::Int(5)) => Side::East,
        _ => Side::Down,
    };
    let flag = |key: &str| matches!(c.get(key), Some(Tag::Byte(b)) if *b != 0);
    let mut moving = Moving::new(block, facing, flag("extending"), flag("source"));
    if let Some(Tag::Float(progress)) = c.get("progress") {
        (moving.progress, moving.previous) = (*progress, *progress);
    }
    Some(moving)
}
