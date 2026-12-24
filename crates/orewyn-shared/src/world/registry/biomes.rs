//! The biome registry: names in the order that the edge sends them in the configuration state.

use crate::world::prelude::*;
use alloc::collections::BTreeMap;

use crate::world::palette::ceil_log2;

/// Biome IDs and names. An ID is the position in the registry that the edge sends to the client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BiomeRegistry {
    names: Vec<String>,
    ids: BTreeMap<String, u32>,
}

impl BiomeRegistry {
    /// A registry of these names, in ID order.
    #[must_use]
    pub fn new(names: Vec<String>) -> Self {
        let ids = names
            .iter()
            .enumerate()
            .map(|(i, n)| (n.clone(), u32::try_from(i).unwrap_or(u32::MAX)))
            .collect();
        Self { names, ids }
    }

    /// The number of biomes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// Whether the registry is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// The ID of a biome.
    #[must_use]
    pub fn id(&self, name: &str) -> Option<u32> {
        self.ids.get(name).copied()
    }

    /// The name of a biome.
    #[must_use]
    pub fn name(&self, id: u32) -> Option<&str> {
        self.names.get(id as usize).map(String::as_str)
    }

    /// Bits of a global biome ID.
    #[must_use]
    pub fn global_bits(&self) -> u8 {
        ceil_log2(u32::try_from(self.names.len()).unwrap_or(u32::MAX))
    }
}
