//! The kernel's side of temporary worlds: their chunks, block writes, resets and saves.

use loam_model::WorldInfo;

use crate::chunks::{BlockWrite, CopyRequest};
use crate::tick::State;
use crate::worlds::BlocksKind;

/// The event of a copy going back to its template.
pub const RESET: &str = "loam:world/reset";

impl State {
    /// Loads a temporary world, with its chunks when it has a template or a generator.
    pub(crate) fn create_temporary(&mut self, info: &WorldInfo, from: &CopyRequest) {
        if self.worlds.row(&info.id).is_some() {
            self.worlds.drop_pending(&info.id);
            return;
        }
        if let Some(chunks) = self.templates.chunks_for(&info.id, from) {
            self.chunks.insert(info.id.clone(), chunks);
        }
        self.load_world(info, false);
    }

    /// Drops the chunks of a world that unloaded.
    pub(crate) fn unload_chunks(&mut self, id: &str) {
        self.chunks.remove(id);
        self.worlds.drop_chunks(id);
    }

    fn publish(&mut self, world: &str) {
        if let Some(chunks) = self.chunks.get(world) {
            self.worlds.publish_chunks(world, chunks.full_chunks());
        }
    }

    pub(crate) fn set_blocks(&mut self, world: &str, writes: &[BlockWrite]) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let done = chunks.write(&self.pool, writes);
        if done.dropped > 0 {
            tracing::warn!(
                world,
                "{} block writes dropped: their chunks are not loaded",
                done.dropped
            );
        }
        self.resend_chunks(world, Some(&done.chunks));
        self.publish(world);
    }

    pub(crate) fn reset_world(&mut self, world: &str) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.reset();
        self.resend_chunks(world, None);
        self.publish(world);
        let handle = self.handles.ensure_world(world);
        self.raise(RESET, handle, world, "");
    }

    pub(crate) fn save_template(&mut self, world: &str, id: &str, path: &str) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let spawn = self.worlds.row(world).map_or((0, 64, 0), |r| {
            let block = |v: f64| {
                #[allow(clippy::cast_possible_truncation, reason = "a spawn point is in range")]
                let b = v.floor() as i32;
                b
            };
            (block(r.spawn.0), block(r.spawn.1), block(r.spawn.2))
        });
        match self.templates.save(&self.pool, chunks, spawn, id, path) {
            Ok(()) => {
                self.worlds.set_catalog(self.templates.catalog());
                tracing::info!(world, template = id, path, "template saved");
            }
            Err(why) => tracing::error!(world, template = id, "the template was not saved: {why}"),
        }
    }

    /// Loads the persistent worlds and publishes what temporary worlds can be made from.
    pub(crate) fn start_worlds(&mut self, persistent: &[WorldInfo]) {
        for w in persistent {
            self.load_world(w, true);
        }
        for id in self.chunks.keys() {
            self.worlds.set_blocks_kind(id, BlocksKind::Chunks);
        }
        self.worlds.set_catalog(self.templates.catalog());
        if let Some(blocks) = self
            .templates
            .settings
            .as_ref()
            .and_then(|s| s.blocks.clone())
        {
            self.worlds.set_block_registry(blocks);
        }
    }
}
