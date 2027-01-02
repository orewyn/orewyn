//! The kernel's side of saved worlds.
// ponytail: files are opened, copied and deleted on the tick thread, which waits. Upgrade path:
// a job that spans ticks, as for the save of a template.

use crate::model::world_storage::WorldStorage;
use orewyn_contracts::logs::{self, Quote};
use std::sync::Arc;

use orewyn_shared::world::Preset;

use crate::model::WorldInfo;

use crate::kernel::chunks::{Record, SavedWorlds};
use crate::kernel::tick::State;
use crate::kernel::worlds::SavedOp;

impl State {
    pub(crate) fn apply_saved(&mut self, op: &SavedOp) {
        // A copy or a delete while a backup reads the folders would leave half a world in it.
        if matches!(op, SavedOp::Copy { .. } | SavedOp::Delete { .. }) {
            self.finish_backup();
        }
        let done = match op {
            SavedOp::Create { id, record } => self.create_saved(id, record),
            SavedOp::Load { id } => self.load_saved(id),
            SavedOp::Copy { source, target } => self.copy_saved(source, target),
            SavedOp::Delete { id } => self.delete_saved(id),
        };
        if let Err(why) = done {
            if let SavedOp::Create { id, .. } | SavedOp::Load { id } = op
                && self.worlds.row(id).is_none()
            {
                self.worlds.drop_pending(id);
            }
            if logs::admits(&self.asked.by, Quote::Refusal) {
                tracing::error!(
                    minecraft.storage.operation = %logs::cut(format_args!("{op:?}")),
                    exception.message = %logs::cut(why),
                    "a change of the saved worlds failed"
                );
            }
        }
        self.worlds.set_catalog(self.templates.catalog());
    }

    fn saved_store(&self) -> Result<&SavedWorlds, String> {
        let saved = self.templates.saved.as_ref();
        saved.ok_or_else(|| "this instance keeps no saved worlds".to_owned())
    }

    fn saved_store_mut(&mut self) -> Result<&mut SavedWorlds, String> {
        let saved = self.templates.saved.as_mut();
        saved.ok_or_else(|| "this instance keeps no saved worlds".to_owned())
    }

    fn create_saved(&mut self, id: &str, record: &Record) -> Result<(), String> {
        if self.worlds.row(id).is_some() {
            return Err(format!("world `{id}` exists"));
        }
        self.saved_store()?.claim(id)?;
        let made = self.open_saved(id, record).and_then(|()| {
            let added = self.saved_store_mut()?.add(id, record.clone());
            if added.is_err() {
                self.unload_world(id);
            }
            added
        });
        if made.is_err() {
            self.saved_store()?.abandon(id);
        }
        made
    }

    fn load_saved(&mut self, id: &str) -> Result<(), String> {
        if self.worlds.row(id).is_some() {
            return Err(format!("world `{id}` is loaded"));
        }
        let record = self.saved_store()?.record(id)?;
        self.open_saved(id, &record)
    }

    fn open_saved(&mut self, id: &str, record: &Record) -> Result<(), String> {
        if let Some(g) = &record.generator
            && !self.templates.generators.contains_key(g)
        {
            // Its new chunks would be saved empty, for good.
            return Err(format!(
                "`{id}` needs the generator `{g}`, which is not there"
            ));
        }
        let store = self.saved_store()?;
        let storage: Arc<dyn WorldStorage> = Arc::clone(&store.storage);
        let path = store.dir(id)?.to_string_lossy().into_owned();
        storage.open(id, &path, &store.dimension)?;
        let [x, y, z] = record.spawn;
        #[allow(clippy::cast_possible_truncation, reason = "a spawn point is in range")]
        let block = (x.floor() as i32, y.floor() as i32, z.floor() as i32);
        let chunks = storage
            .world_ready(id, record.seed, Some(block), &Preset::default())
            .and_then(|()| {
                self.templates
                    .saved_chunks(id, record, Arc::clone(&storage))
                    .ok_or_else(|| "this instance has no block registry".to_owned())
            });
        let mut chunks = match chunks {
            Ok(chunks) => chunks,
            Err(why) => {
                let _ = storage.close(id);
                return Err(why);
            }
        };
        if let Some(searchable) = chunks.searchable() {
            self.worlds.publish_generator(searchable);
        }
        chunks.backing_up = self.health.backups.copying();
        self.chunks.insert(id.to_owned(), chunks);
        let values = self.saved_store()?.values(id)?;
        let commands = Arc::make_mut(&mut self.commands);
        commands.world_values.insert(id.to_owned(), values);
        let info = WorldInfo {
            id: id.to_owned(),
            spawn: (x, y, z),
            rotation: record.rotation,
        };
        self.load_world(&info, false);
        self.worlds.mark_saved(id);
        Ok(())
    }

    /// Writes the changes of a loaded world. An error when some could not be written.
    pub(crate) fn flush_world(&mut self, id: &str) -> Result<(), String> {
        // A world that unloads must be written now, so the copy is waited for.
        if self.chunks.get(id).is_some_and(|c| c.backing_up) {
            self.finish_backup();
        }
        self.finish_loads(id);
        self.settle_entities(id);
        let Some(chunks) = self.chunks.get_mut(id) else {
            return Ok(());
        };
        chunks.flush(&self.pool);
        let unsaved = chunks.unsaved();
        if unsaved > 0 {
            return Err(format!("{unsaved} chunks of `{id}` could not be saved"));
        }
        // None when they could not be read: the file is not written over.
        if let Some(values) = self.commands.world_values.get(id) {
            values
                .write(&self.worlds.values_of(id))
                .map_err(|e| format!("the plugin values of `{id}` could not be saved: {e}"))?;
        }
        Ok(())
    }

    /// Ends the use of the storage of a saved world that unloaded.
    pub(crate) fn close_saved(&mut self, id: &str) {
        self.worlds.set_written(id, false);
        Arc::make_mut(&mut self.commands).world_values.remove(id);
        if let Some(store) = &self.templates.saved
            && let Err(why) = store.storage.close(id)
            && logs::admits(&self.asked.by, Quote::Refusal)
        {
            tracing::error!(
                minecraft.world.id = %logs::cut(id),
                exception.message = %logs::cut(why),
                "the storage did not close"
            );
        }
    }

    fn copy_saved(&mut self, source: &str, target: &str) -> Result<(), String> {
        self.flush_world(source)?;
        self.saved_store_mut()?.copy(source, target)
    }

    fn delete_saved(&mut self, id: &str) -> Result<(), String> {
        if self.worlds.row(id).is_some_and(|r| !r.saved) {
            return Err(format!("`{id}` is loaded as another kind of world"));
        }
        self.unload_world(id);
        if self.worlds.row(id).is_some() {
            return Err(format!("`{id}` did not unload"));
        }
        self.saved_store_mut()?.delete(id)
    }
}
