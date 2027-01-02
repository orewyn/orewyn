//! The bytes of the maps that another version of the heightmaps does not share.

use alloc::sync::Arc;

use super::{Heightmaps, Low, Map};
use crate::world::chunk_memory::COUNTERS;

impl Heightmaps {
    /// The bytes of the maps that `newer` does not share.
    pub(crate) fn bytes_apart(&self, newer: Option<&Self>) -> usize {
        let newer = |at: usize| newer.and_then(|n| n.maps.get(at)?.as_ref());
        let maps = self.maps.iter().enumerate();
        maps.filter_map(|(at, map)| Some(map.as_ref()?.bytes_apart(newer(at))))
            .sum()
    }
}

impl Map {
    fn bytes_apart(&self, newer: Option<&Self>) -> usize {
        match (self, newer) {
            (Self::Low(own), Some(Self::Low(new))) if Arc::ptr_eq(own, new) => 0,
            (Self::Tall(own), Some(Self::Tall(new))) if Arc::ptr_eq(own, new) => 0,
            (Self::Low(_), _) => size_of::<Low>() + COUNTERS,
            (Self::Tall(_), _) => size_of::<[u16; 256]>() + COUNTERS,
        }
    }
}
