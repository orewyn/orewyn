//! The kernel's side of temporary worlds: their chunks, resets and saves.

use crate::model::WorldInfo;

use crate::kernel::chunks::CopyRequest;
use crate::kernel::tick::State;

/// The event of a copy going back to its template.
pub const RESET: &str = "orewyn:world/reset";

impl State {
    /// Loads a temporary world, with its chunks when it has a template or a generator.
    pub(crate) fn create_temporary(&mut self, info: &WorldInfo, from: &CopyRequest) {
        if self.worlds.row(&info.id).is_some() {
            self.worlds.drop_pending(&info.id);
            return;
        }
        if let Some(chunks) = self.templates.chunks_for(&info.id, from) {
            if let Some(searchable) = chunks.searchable() {
                self.worlds.publish_generator(searchable);
            }
            self.chunks.insert(info.id.clone(), chunks);
        }
        self.load_world(info, false);
    }

    /// Drops the chunks of a world that unloaded.
    pub(crate) fn unload_chunks(&mut self, id: &str) {
        self.chunks.remove(id);
        self.parts
            .set_circuits(id, std::collections::BTreeSet::new());
        self.parts.keep(id, std::iter::empty());
        self.worlds.drop_chunks(id);
        self.forget_settings(id);
        self.worlds.drop_generator(id);
        self.blocks.changed.remove(id);
    }

    pub(crate) fn reset_world(&mut self, world: &str) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.reset();
        self.resend_world(world);
        self.worlds.drop_chunks(world);
        self.blocks.forget_explosions(world);
        self.blocks.changed.remove(world);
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

    /// Publishes what temporary worlds can be made from.
    pub(crate) fn publish_templates(&self) {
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
