//! `orewyn:loot/map`: the maps that loot rolls make
//! ([ADR-3208](../../../../docs/adr/ADR-3208-a-plugin-draws-the-biome-preview-of-a-loot-map.md)).

use std::sync::{Mutex, PoisonError};

use crate::kernel::events::chain::New;
use crate::kernel::events::wire::Body;
use crate::kernel::tick::State;

const LOOT_MAP: &str = "orewyn:loot/map";

/// One map that a roll made.
#[derive(Debug)]
pub(crate) struct LootMade {
    pub(crate) world: String,
    pub(crate) map: i32,
    /// The `x` and `z` that the map points to.
    pub(crate) at: [i32; 2],
    /// The structure tag that was searched, without `#`.
    pub(crate) destination: String,
}

impl LootMade {
    /// The map number, `x` and `z` as little-endian `i32`, then the tag.
    fn payload(&self) -> Vec<u8> {
        let [x, z] = self.at;
        let mut out: Vec<u8> = [self.map, x, z]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect();
        out.extend(self.destination.bytes());
        out
    }
}

/// The maps of loot that no event has told of. A roll only borrows the shelf, so it is
/// behind a lock.
#[derive(Debug, Default)]
pub(crate) struct OfLoot(Mutex<Vec<LootMade>>);

impl OfLoot {
    pub(crate) fn push(&self, made: LootMade) {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.push(made);
    }

    fn take(&self) -> Vec<LootMade> {
        std::mem::take(&mut *self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn is_empty(&self) -> bool {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.is_empty()
    }
}

impl State {
    /// Whether a plugin has a map of loot to hear of.
    pub(crate) fn tells_loot_maps(&self) -> bool {
        let maps = self.inventories.maps.as_ref();
        maps.is_some_and(|shelf| !shelf.of_loot.is_empty()) && self.watched(LOOT_MAP)
    }

    /// The events of the maps that loot made.
    pub(crate) fn loot_map_events(&mut self) -> Vec<New> {
        let maps = self.inventories.maps.as_ref();
        let made = maps.map(|shelf| shelf.of_loot.take()).unwrap_or_default();
        if !self.watched(LOOT_MAP) {
            return Vec::new();
        }
        made.into_iter()
            .map(|made| New {
                event: LOOT_MAP.into(),
                body: Body::Custom(made.payload()),
                world: self.world_names.share(&made.world),
                reply: None,
            })
            .collect()
    }
}
