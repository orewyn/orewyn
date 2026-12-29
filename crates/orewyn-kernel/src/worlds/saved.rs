//! Requests about saved worlds: create, load, copy and delete. Each is applied at the end of
//! the tick.

use orewyn_contracts::contracts::Handle;

use super::{Op, Sender, Worlds, lock_err};
use crate::kernel::chunks::{Record, valid_saved_id};

/// A change of the saved worlds.
#[derive(Debug)]
pub enum SavedOp {
    /// Makes a world and loads it.
    Create {
        /// Its ID.
        id: String,
        /// How it is made.
        record: Record,
    },
    /// Loads a saved world.
    Load {
        /// Its ID.
        id: String,
    },
    /// Copies a saved world to a new one.
    Copy {
        /// The one that is copied.
        source: String,
        /// The new one.
        target: String,
    },
    /// Unloads a saved world if it is loaded, and deletes its files.
    Delete {
        /// Its ID.
        id: String,
    },
}

/// What a plugin asks a new saved world to be.
#[derive(Debug, Default)]
pub struct NewWorld {
    /// Its ID.
    pub id: String,
    /// Its spawn point; `None` takes the default world's.
    pub spawn: Option<(f64, f64, f64)>,
    /// The generator of its new chunks.
    pub generator: Option<String>,
    /// The seed for the generator.
    pub seed: Option<i64>,
}

impl Worlds {
    /// The saved worlds, in ID order.
    ///
    /// # Errors
    ///
    /// A poisoned lock.
    pub fn saved_worlds(&self) -> Result<Vec<String>, String> {
        let catalog = self.catalog.read().map_err(|_| lock_err())?;
        Ok(catalog.saved.iter().cloned().collect())
    }

    fn is_saved(&self, id: &str) -> Result<bool, String> {
        Ok(self
            .catalog
            .read()
            .map_err(|_| lock_err())?
            .saved
            .contains(id))
    }

    /// Takes `id` for a saved world that this tick makes.
    fn reserve(&self, id: &str) -> Result<(), String> {
        if !valid_saved_id(id) {
            return Err(format!(
                "`{id}` is not an ID of a saved world (`namespace:name` without `/`, not `minecraft`)"
            ));
        }
        let catalog = self.catalog.read().map_err(|_| lock_err())?;
        let dir = self.dir.read().map_err(|_| lock_err())?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let taken = catalog.saved.contains(id)
            || q.is_saving(id)
            || dir.worlds.contains_key(id)
            || q.coming(id).is_some();
        if taken {
            return Err(format!("world `{id}` exists"));
        }
        if catalog.saved.len() + q.saving_beside(&catalog.saved) >= catalog.max_saved {
            return Err(format!(
                "too many saved worlds: `worlds.max-saved` is {}",
                catalog.max_saved
            ));
        }
        q.saving.insert(id.to_owned());
        Ok(())
    }

    /// Takes a place under `worlds.max` for a world that this tick loads.
    fn load_slot(&self, id: &str) -> Result<(), String> {
        let dir = self.dir.read().map_err(|_| lock_err())?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        if dir.worlds.contains_key(id) || q.coming(id).is_some() {
            return Err(format!("world `{id}` is loaded"));
        }
        if dir.worlds.len() + q.coming_beside(&dir.worlds) >= self.limits.max_worlds {
            return Err(format!(
                "too many worlds: `worlds.max` is {}",
                self.limits.max_worlds
            ));
        }
        q.pending.insert(id.to_owned(), false);
        Ok(())
    }

    /// Asks for a new saved world, loaded from the end of the tick.
    ///
    /// # Errors
    ///
    /// A bad or used ID, an unknown generator, or no room under `worlds.max` or
    /// `worlds.max-saved`.
    pub fn create_saved(&self, by: &Sender<'_>, new: NewWorld) -> Result<Handle, String> {
        if let Some(g) = &new.generator
            && !self
                .catalog
                .read()
                .map_err(|_| lock_err())?
                .generators
                .contains(g)
        {
            return Err(format!("no generator `{g}`"));
        }
        let (spawn, rotation) = new
            .spawn
            .map(|spawn| (spawn, [0.0; 2]))
            .or_else(|| self.default_spawn())
            .unwrap_or(((0.5, 64.0, 0.5), [0.0; 2]));
        self.reserve(&new.id)?;
        self.load_slot(&new.id)?;
        let record = Record {
            spawn: spawn.into(),
            rotation,
            generator: new.generator,
            seed: new.seed.unwrap_or(0),
        };
        let id = new.id.clone();
        self.push(by, Op::Saved(SavedOp::Create { id: new.id, record }))?;
        Ok(self.handles.ensure_world(&id))
    }

    /// Asks to load a saved world, from the end of the tick.
    ///
    /// # Errors
    ///
    /// No such saved world, it is loaded, or no room under `worlds.max`.
    pub fn load_saved(&self, by: &Sender<'_>, id: &str) -> Result<Handle, String> {
        if !self.is_saved(id)? {
            return Err(format!("no saved world `{id}`"));
        }
        self.load_slot(id)?;
        self.push(by, Op::Saved(SavedOp::Load { id: id.to_owned() }))?;
        Ok(self.handles.ensure_world(id))
    }

    /// Asks to copy a saved world, loaded or not, to a new one that is not loaded.
    ///
    /// # Errors
    ///
    /// No such source, or a target that [`Worlds::create_saved`] would refuse.
    pub fn copy_saved(&self, by: &Sender<'_>, source: &str, target: &str) -> Result<(), String> {
        if !self.is_saved(source)? {
            return Err(format!("no saved world `{source}`"));
        }
        self.reserve(target)?;
        self.push(
            by,
            Op::Saved(SavedOp::Copy {
                source: source.to_owned(),
                target: target.to_owned(),
            }),
        )
    }

    /// Asks to delete a saved world; a loaded one is unloaded first.
    ///
    /// # Errors
    ///
    /// No such saved world: a world of the config is never one.
    pub fn delete_saved(&self, by: &Sender<'_>, id: &str) -> Result<(), String> {
        if !self.is_saved(id)? {
            return Err(format!("no saved world `{id}`"));
        }
        self.push(by, Op::Saved(SavedOp::Delete { id: id.to_owned() }))
    }
}
