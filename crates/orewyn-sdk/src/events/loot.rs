//! The events of loot: the request for table edits and the maps that rolls make.

use alloc::string::String;

use super::decl::event;
use super::progress::text;

/// `orewyn:loot/load`: the loot tables are ready for edits, in the first tick and
/// after each reload. React to it with
/// `#[orewyn::react("orewyn:loot/load")]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LootLoad;

/// `orewyn:loot/map`: a roll of a loot table made a treasure or explorer map, which is in
/// the world of the reaction. A plugin draws on it with [`Ctx`](crate::Ctx) and reads its
/// middle and scale with `map_info`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LootMap {
    /// The number of the map.
    pub map: i32,
    /// The block x that it points to.
    pub x: i32,
    /// The block z that it points to.
    pub z: i32,
    /// The structure tag that was searched, such as `minecraft:on_treasure_maps`.
    pub destination: String,
}

impl LootMap {
    pub(crate) fn from_payload(payload: &[u8]) -> Option<Self> {
        let (words, rest) = payload.split_first_chunk::<12>()?;
        let (words, _) = words.as_chunks::<4>();
        let [map, x, z] = <[[u8; 4]; 3]>::try_from(words).ok()?;
        Some(Self {
            map: i32::from_le_bytes(map),
            x: i32::from_le_bytes(x),
            z: i32::from_le_bytes(z),
            destination: text(rest)?,
        })
    }
}

event! {
    LootLoad => "orewyn:loot/load";
    LootMap => "orewyn:loot/map";
}
