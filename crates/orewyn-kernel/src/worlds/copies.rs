//! Requests about temporary worlds and their blocks: create, reset and save as a template.

use crate::model::WorldInfo;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use orewyn_contracts::PluginId;
use orewyn_contracts::contracts::Handle;

use super::{Op, Sender, Worlds, lock_err};
use crate::kernel::Target;
use crate::kernel::chunks::CopyRequest;

/// A spawn point that storage keeps, with its yaw and pitch.
pub type KeptSpawn = ((i32, i32, i32), [f32; 2]);

/// The templates and generators that temporary worlds can name.
#[derive(Debug, Clone, Default)]
pub struct Catalog {
    /// Each template with the spawn point that it keeps, and its yaw and pitch.
    pub templates: BTreeMap<String, Option<KeptSpawn>>,
    /// The generator IDs.
    pub generators: BTreeSet<String>,
    /// The saved worlds.
    pub saved: BTreeSet<String>,
    /// The most saved worlds; 0 refuses them all.
    pub max_saved: usize,
}

/// The folder of the working folder that a plugin writes files to
/// ([ADR-0613](../../../../docs/adr/ADR-0613-plugins-write-files-only-under-exports.md)).
const EXPORTS: &str = "exports";

/// Checks the path that a plugin writes a new template or export to: inside `exports/`, so
/// that it cannot put a file where the instance reads one, and holding nothing yet, so that
/// it can never overwrite files.
///
/// # Errors
///
/// A path outside `exports/`, a `..`, or a folder that is not empty.
pub fn check_template_path(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    let mut parts = p.components();
    let inside = parts.next() == Some(Component::Normal(EXPORTS.as_ref()))
        && parts.clone().next().is_some()
        && parts.all(|c| matches!(c, Component::Normal(_)));
    if !inside {
        return Err(format!(
            "`{path}` is not a path inside `{EXPORTS}/` without `..`"
        ));
    }
    let empty = match std::fs::read_dir(p) {
        Ok(mut entries) => entries.next().is_none(),
        Err(_) => !p.exists(),
    };
    if empty {
        Ok(())
    } else {
        Err(format!("`{path}` exists and is not an empty folder"))
    }
}

impl Worlds {
    /// Sets the templates and generators that temporary worlds can name.
    pub(crate) fn set_catalog(&self, catalog: Catalog) {
        self.catalog.set(catalog);
    }

    /// Asks for a temporary world. It starts at the end of the tick. With no `spawn` it has the
    /// spawn point of its template, or else of the default world.
    ///
    /// # Errors
    ///
    /// A bad or used ID, no room under `worlds.max`, or an unknown template or generator.
    pub fn create(
        &self,
        by: &Sender<'_>,
        id: &str,
        spawn: Option<(f64, f64, f64)>,
        from: CopyRequest,
    ) -> Result<Handle, String> {
        let valid = id.parse::<PluginId>().is_ok() && !id.starts_with("minecraft:");
        if !valid {
            return Err(format!(
                "`{id}` is not a world ID (`namespace:name`, not `minecraft`)"
            ));
        }
        let kept = self.check_request(&from)?;
        let kept = kept.map(|((x, y, z), rotation)| {
            let spawn = (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5);
            (spawn, rotation)
        });
        let (spawn, rotation) = spawn
            .map(|spawn| (spawn, [0.0; 2]))
            .or(kept)
            .or_else(|| self.default_spawn())
            .unwrap_or(((0.5, 64.0, 0.5), [0.0; 2]));
        let copy = from.template.is_some();
        let saved = self
            .catalog
            .read()
            .map_err(|_| lock_err())?
            .saved
            .contains(id);
        let dir = self.dir.read().map_err(|_| lock_err())?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        if saved || q.is_saving(id) || dir.worlds.contains_key(id) || q.coming(id).is_some() {
            return Err(format!("world `{id}` exists"));
        }
        if dir.worlds.len() + q.coming_beside(&dir.worlds) >= self.limits.max_worlds {
            return Err(format!(
                "too many worlds: `worlds.max` is {}",
                self.limits.max_worlds
            ));
        }
        q.pending.insert(id.to_owned(), copy);
        Self::push_locked(
            &mut q,
            by,
            Op::Create {
                info: WorldInfo {
                    id: id.to_owned(),
                    spawn,
                    rotation,
                },
                from,
            },
        );
        drop(q);
        drop(dir);
        Ok(self.handles.ensure_world(id))
    }

    /// The spawn point of the default world, and its yaw and pitch.
    pub(super) fn default_spawn(&self) -> Option<((f64, f64, f64), [f32; 2])> {
        self.row(&self.default).map(|r| (r.spawn, r.rotation))
    }

    /// The spawn point that the template of a request keeps.
    fn check_request(&self, from: &CopyRequest) -> Result<Option<KeptSpawn>, String> {
        let c = self.catalog.read().map_err(|_| lock_err())?;
        if let Some(g) = &from.generator
            && !c.generators.contains(g)
        {
            return Err(format!("no generator `{g}`"));
        }
        match &from.template {
            Some(t) => c
                .templates
                .get(t)
                .copied()
                .ok_or_else(|| format!("no template `{t}`")),
            None => Ok(None),
        }
    }

    /// The world ID of a world handle.
    pub(super) fn world_id(&self, world: Handle) -> Result<String, String> {
        let id = self.handles.resolve_world(world);
        id.ok_or_else(|| "not a live world handle".to_owned())
    }

    /// The ID of the world that a handle names, also one that this tick creates.
    pub(super) fn known(&self, world: Handle) -> Result<String, String> {
        let id = self
            .handles
            .resolve_world(world)
            .filter(|id| self.is_copy(id).is_some());
        id.ok_or_else(|| "not a live world handle".to_owned())
    }

    /// As [`Worlds::known`], written over `id`, for a call that is made for every mob in
    /// every tick.
    pub(super) fn known_into(&self, world: Handle, id: &mut String) -> Result<(), String> {
        let named = self.handles.with_target(world, |t| match t {
            Target::World(w) => {
                id.clear();
                id.push_str(w);
                true
            }
            Target::Entity(_) => false,
        });
        (named == Some(true) && self.is_copy(id).is_some())
            .then_some(())
            .ok_or_else(|| "not a live world handle".to_owned())
    }

    fn is_copy(&self, id: &str) -> Option<bool> {
        self.row(id)
            .map(|r| r.copy)
            .or_else(|| self.queue.lock().ok()?.coming(id))
    }

    fn copy_target(&self, world: Handle) -> Result<String, String> {
        let id = self.known(world)?;
        if self.is_copy(&id) == Some(true) {
            Ok(id)
        } else {
            Err(format!("`{id}` is not a copy of a template"))
        }
    }

    /// Asks to drop the changes of a copy.
    ///
    /// # Errors
    ///
    /// The world is not a copy of a template.
    pub fn reset(&self, by: &Sender<'_>, world: Handle) -> Result<(), String> {
        let world = self.copy_target(world)?;
        self.push(by, Op::Reset { world })
    }

    /// Asks to save a copy as a new template.
    ///
    /// # Errors
    ///
    /// The world is not a copy, the ID is bad or taken, or the path may not be written.
    pub fn save_template(
        &self,
        by: &Sender<'_>,
        world: Handle,
        id: &str,
        path: &str,
    ) -> Result<(), String> {
        let world = self.copy_target(world)?;
        if id.parse::<PluginId>().is_err() {
            return Err(format!("`{id}` is not a template ID (`namespace:name`)"));
        }
        let taken = self
            .catalog
            .read()
            .map_err(|_| lock_err())?
            .templates
            .contains_key(id);
        if taken {
            return Err(format!("template `{id}` exists"));
        }
        check_template_path(path)?;
        self.push(
            by,
            Op::SaveTemplate {
                world,
                id: id.to_owned(),
                path: path.to_owned(),
            },
        )
    }
}
