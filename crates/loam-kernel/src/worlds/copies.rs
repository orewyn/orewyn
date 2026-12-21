//! Requests about temporary worlds and their blocks: create, write, reset and save as a
//! template.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};

use loam_contracts::Handle;
use loam_plugin::PluginId;

use super::{Op, Sender, Worlds, lock_err};
use crate::chunks::{BlockWrite, CopyRequest};

/// The most blocks in one write.
pub const MAX_WRITES: usize = 65_536;

/// What a plugin can change in a world.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BlocksKind {
    /// A world with no chunks.
    #[default]
    None,
    /// A world with chunks: its blocks can be written.
    Chunks,
    /// A copy of a template: it can also be reset and saved.
    Copy,
}

/// The templates and generators that temporary worlds can name.
#[derive(Debug, Default)]
pub struct Catalog {
    /// Each template with the spawn point that it keeps.
    pub templates: BTreeMap<String, Option<(i32, i32, i32)>>,
    /// The generator IDs.
    pub generators: BTreeSet<String>,
}

/// Checks the folder that a new template is written to: a relative path inside the working
/// folder that holds nothing yet, so that a plugin can never overwrite files.
///
/// # Errors
///
/// An absolute path, a `..`, or a folder that is not empty.
pub fn check_template_path(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if path.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(format!("`{path}` is not a relative path without `..`"));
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
        if let Ok(mut c) = self.catalog.write() {
            *c = catalog;
        }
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
        let spawn = spawn
            .or_else(|| {
                kept.map(|(x, y, z)| (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5))
            })
            .or_else(|| self.row(&self.default).map(|r| r.spawn))
            .unwrap_or((0.5, 64.0, 0.5));
        let kind = match (&from.template, &from.generator) {
            (Some(_), _) => BlocksKind::Copy,
            (None, Some(_)) => BlocksKind::Chunks,
            (None, None) => BlocksKind::None,
        };
        let dir = self.dir.read().map_err(|_| lock_err())?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        if dir.worlds.contains_key(id) || q.pending.contains_key(id) {
            return Err(format!("world `{id}` exists"));
        }
        if dir.worlds.len() + q.pending.len() >= self.limits.max_worlds {
            return Err(format!(
                "too many worlds: `worlds.max` is {}",
                self.limits.max_worlds
            ));
        }
        q.pending.insert(id.to_owned(), kind);
        Self::push_locked(
            &mut q,
            by,
            Op::Create {
                id: id.to_owned(),
                spawn,
                from,
            },
        );
        drop(q);
        drop(dir);
        Ok(self.handles.ensure_world(id))
    }

    /// The spawn point that the template of a request keeps.
    fn check_request(&self, from: &CopyRequest) -> Result<Option<(i32, i32, i32)>, String> {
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

    /// The world that a handle names and what can change in it, also one that this tick creates.
    fn target(&self, world: Handle) -> Result<(String, BlocksKind), String> {
        let id = self
            .handles
            .resolve_world(world)
            .ok_or("not a live world handle")?;
        let kind = self.row(&id).map(|r| r.blocks).or_else(|| {
            self.queue
                .lock()
                .ok()
                .and_then(|q| q.pending.get(&id).copied())
        });
        match kind {
            Some(k) => Ok((id, k)),
            None => Err(format!("no world `{id}`")),
        }
    }

    fn copy_target(&self, world: Handle) -> Result<String, String> {
        match self.target(world)? {
            (id, BlocksKind::Copy) => Ok(id),
            (id, _) => Err(format!("`{id}` is not a copy of a template")),
        }
    }

    /// Asks to set blocks at the end of the tick.
    ///
    /// # Errors
    ///
    /// A world with no chunks, too many writes, or a state that does not exist.
    pub fn set_blocks(
        &self,
        by: &Sender<'_>,
        world: Handle,
        writes: Vec<BlockWrite>,
    ) -> Result<(), String> {
        let (id, kind) = self.target(world)?;
        if kind == BlocksKind::None {
            return Err(format!("`{id}` has no chunks to write in"));
        }
        if writes.len() > MAX_WRITES {
            return Err(format!("at most {MAX_WRITES} blocks in one call"));
        }
        for (_, state) in &writes {
            self.state_name(*state)?;
        }
        self.push(by, Op::SetBlocks { world: id, writes })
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
