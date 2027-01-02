//! The limit on the memory that old views hold.

use std::sync::Arc;

use super::super::Worlds;
use super::super::blocks::Snapshot;

/// The bytes of the chunks of `old` that `new` no longer shares: what `old` alone keeps.
fn held(old: &Snapshot, new: &Snapshot) -> usize {
    let mut bytes = 0;
    for (world, chunks) in old {
        let now = new.get(world);
        for (pos, chunk) in chunks {
            let shared = now.and_then(|w| w.get(pos));
            if !shared.is_some_and(|n| Arc::ptr_eq(n, chunk)) {
                bytes += chunk.bytes_apart(shared.map(Arc::as_ref));
            }
        }
    }
    bytes
}

impl Worlds {
    /// Moves each plugin whose kept view alone holds more than `max` bytes to the newest
    /// view. Returns each such plugin with the name that it gave to be told by.
    // ponytail: counts chunks and what they carry, which are nearly all of a view; count
    // entity and player tables too if plugins keep views of instances with few chunks.
    pub(crate) fn drop_heavy_views(&self, max: usize) -> Vec<(String, String)> {
        let latest = self.latest_view();
        let Ok(new) = latest.chunks.read() else {
            return Vec::new();
        };
        let mut moved = Vec::new();
        self.readers().kept.retain(|plugin, (view, name)| {
            let over = view.chunks.read().is_ok_and(|old| held(&old, &new) > max);
            if over {
                moved.push((plugin.clone(), name.clone()));
            }
            !over
        });
        moved
    }
}
