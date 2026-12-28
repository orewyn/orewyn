//! The maps that plugins make (`host:maps`).

use std::sync::Arc;

use super::share::Limit;
use super::{Sender, Worlds, lock_err};
use crate::kernel::maps::MapShelf;
use crate::model::map::{MAX_SCALE, MapData};
use orewyn_contracts::contracts::Handle;

/// The most maps that one plugin makes in one tick. Each takes 16 KiB until the instance
/// stops.
const MAX_MADE: usize = 64;

impl Worlds {
    /// Sets where the maps of the save are kept.
    pub(crate) fn set_maps(&self, maps: Option<Arc<MapShelf>>) {
        self.maps.set(maps);
    }

    /// Makes a blank map of the cell of `scale` that holds the block `at`, and returns its
    /// number.
    ///
    /// # Errors
    ///
    /// A stale world handle, a scale over [`MAX_SCALE`], a plugin that made [`MAX_MADE`]
    /// maps in this tick, an instance that keeps no maps, or a save that does not take it.
    pub fn create_map(
        &self,
        by: &Sender<'_>,
        world: Handle,
        at: [i32; 2],
        scale: u8,
    ) -> Result<i32, String> {
        let world = self.known(world)?;
        if scale > MAX_SCALE {
            return Err(format!("a scale is 0 to {MAX_SCALE}"));
        }
        let maps = self.maps.read().map_err(|_| lock_err())?;
        let maps = maps
            .as_ref()
            .as_ref()
            .ok_or("this instance keeps no maps")?;
        {
            let mut q = self.queue.lock().map_err(|_| lock_err())?;
            if q.share.used(by.plugin, Limit::Maps).0 >= MAX_MADE {
                return Err(format!(
                    "a plugin makes at most {MAX_MADE} maps in one tick"
                ));
            }
            q.share.record(by.plugin, Limit::Maps, 1, 0);
        }
        let made = maps.create(MapData::fresh(&world, at, scale));
        made.ok_or_else(|| "the map was not saved".to_owned())
    }
}
