//! What the items, paintings and trades take from the vanilla files alone, before tags and
//! data packs, as the prepared data file of an instance keeps it
//! ([ADR-2971](../../../../../docs/adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)).

use std::collections::{BTreeMap};

use serde::{Deserialize, Serialize};

use super::{Instrument, ItemKind};

/// The item data of the vanilla files of one game version.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct ItemFiles {
    /// By name. The blocks of a tool rule and the items that repair are as they are
    /// written, so tags are still to be resolved.
    pub items: Vec<ItemKind>,
    /// The `instrument` registry, by name.
    pub instruments: BTreeMap<String, Instrument>,
    /// The width and height of each painting variant.
    pub paintings: BTreeMap<String, (u8, u8)>,
    /// What the grindstone and the loom take.
    pub stations: StationFiles,
}

/// What the grindstone and the loom take from the vanilla files.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct StationFiles {
    /// The tag of banner patterns that an item provides, by item.
    pub banner_patterns: BTreeMap<String, String>,
}
