//! The kernel's side of temporary worlds: their chunks, resets and saves.

use crate::model::WorldInfo;
use orewyn_contracts::logs::{self, Quote};

use crate::kernel::chunks::CopyRequest;
use crate::kernel::drops::block_of;
use crate::kernel::tick::State;
use crate::kernel::world_events::UNLOADED;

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

    /// Unloads a temporary world: its players leave and it goes. A persistent world stays.
    pub(crate) fn unload_world(&mut self, id: &str) {
        if self.worlds.row(id).is_none_or(|r| r.persistent) {
            return;
        }
        let saved = self.worlds.row(id).is_some_and(|r| r.saved);
        // A saved world stays loaded until its changes are written.
        if saved && let Err(why) = self.flush_world(id) {
            if logs::admits(&self.asked.by, Quote::Refusal) {
                tracing::error!(
                    minecraft.world.id = %logs::cut(id),
                    exception.message = %logs::cut(why),
                    "the world stays loaded"
                );
            }
            return;
        }
        self.stop_test(id, None);
        let default = self.worlds.default_world().to_owned();
        for entity in self.worlds.players_in(id) {
            self.move_player(entity, &default);
        }
        self.pending_events
            .push(crate::kernel::world_events::of(UNLOADED, id, None));
        self.worlds.remove_world(id);
        self.worlds.forget_values(id);
        self.npcs.unload(id);
        self.drop_listeners_in(id);
        self.worlds.drop_chunk_tickets(|_, w| w == id);
        self.tracking.unload(id);
        self.drop_entities(id, saved);
        self.worlds.forget_npcs(|k| k.world == id);
        self.unload_chunks(id);
        if saved {
            self.close_saved(id);
        }
        self.store.touch_layout();
        if let Some(id) = logs::quote(&self.asked.by, Quote::Report, id) {
            tracing::info!(minecraft.world.id = %id, "world unloaded");
        }
    }

    /// Drops the chunks of a world that unloaded.
    pub(crate) fn unload_chunks(&mut self, id: &str) {
        self.chunks.remove(id);
        self.work_out_critical();
        self.activity
            .set_circuits(id, std::collections::BTreeSet::new());
        self.activity.keep(id, std::iter::empty());
        self.worlds.drop_chunks(id);
        self.forget_settings(id);
        self.worlds.drop_generator(id);
        self.blocks.changed.remove(id);
    }

    pub(crate) fn reset_world(&mut self, world: &str) {
        self.stop_test(world, None);
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        chunks.reset();
        // Those of the template come back with its chunks.
        self.drop_unowned_entities(world);
        self.forget_points_of(world);
        self.resend_world(world);
        self.worlds.drop_chunks(world);
        self.blocks.forget_explosions(world);
        self.worlds.forget_values(world);
        self.blocks.changed.remove(world);
        let handle = self.handles.ensure_world(world);
        self.raise(RESET, handle, world, "");
    }

    pub(crate) fn save_template(&mut self, world: &str, id: &str, path: &str) {
        // The template holds what was written before it was asked for, as an export does.
        self.finish_loads(world);
        self.settle_entities(world);
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let spawn = self.worlds.row(world).map_or(((0, 64, 0), [0.0; 2]), |r| {
            let [x, y, z] = block_of(r.spawn.into());
            ((x, y, z), r.rotation)
        });
        match self.templates.save(&self.pool, chunks, spawn, id, path) {
            Ok(()) => {
                self.worlds.set_catalog(self.templates.catalog());
                if logs::admits(&self.asked.by, Quote::Report) {
                    tracing::info!(
                        minecraft.world.id = %logs::cut(world),
                        minecraft.world.template.id = %logs::cut(id),
                        file.path = %logs::cut(path),
                        "template saved"
                    );
                }
            }
            Err(why) => {
                if logs::admits(&self.asked.by, Quote::Refusal) {
                    tracing::error!(
                        minecraft.world.id = %logs::cut(world),
                        minecraft.world.template.id = %logs::cut(id),
                        exception.message = %logs::cut(why),
                        "the template was not saved"
                    );
                }
            }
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
