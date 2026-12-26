//! Requests to write worlds, from `host:storage/write`: save, write stored chunks and export.

use crate::plugin::logs::{self, Quote};
use std::collections::{BTreeMap, BTreeSet};

use crate::plugin::contracts::Handle;
use orewyn_shared::world::ChunkPos;

use super::{Op, Sender, Worlds, check_template_path, lock_err};
use crate::kernel::chunks::{ExportFormat, Region};

/// The most chunks that one plugin loads for stored writes in one tick.
pub const MAX_STORED_CHUNKS: usize = 64;

/// An export as a plugin asked for it.
#[derive(Debug)]
pub struct ExportRequest {
    /// The format.
    pub format: ExportFormat,
    /// The file or folder.
    pub path: String,
    /// The box; `None` for the whole world.
    pub region: Option<Region>,
}

#[derive(Debug)]
struct Export {
    plugin: String,
    /// `None` while it runs.
    result: Option<Result<(), String>>,
}

/// What the plugin calls know about storage.
#[derive(Debug, Default)]
pub(super) struct Storage {
    /// The worlds whose changes reach storage.
    writable: BTreeSet<String>,
    /// The last export of each plugin, by path.
    exports: BTreeMap<String, Export>,
}

impl Worlds {
    /// Sets the worlds whose changes reach storage.
    pub(crate) fn set_writable(&self, worlds: BTreeSet<String>) {
        if let Ok(mut s) = self.storage.lock() {
            s.writable = worlds;
        }
    }

    /// Adds or takes one world whose changes reach storage.
    pub(crate) fn set_written(&self, world: &str, written: bool) {
        if let Ok(mut s) = self.storage.lock() {
            if written {
                s.writable.insert(world.to_owned());
            } else {
                s.writable.remove(world);
            }
        }
    }

    /// The ID of a world that storage is written for.
    fn writable(&self, world: Handle) -> Result<String, String> {
        let id = self.known(world)?;
        if self
            .storage
            .lock()
            .map_err(|_| lock_err())?
            .writable
            .contains(&id)
        {
            Ok(id)
        } else {
            Err(format!("`{id}` is never written to storage"))
        }
    }

    /// Asks to save the changed chunks of a world.
    ///
    /// # Errors
    ///
    /// The world is never written.
    pub fn save_world(&self, by: &Sender<'_>, world: Handle) -> Result<(), String> {
        let world = self.writable(world)?;
        self.push(by, Op::SaveWorld { world })
    }

    /// Asks to set blocks, also in stored chunks that are not loaded.
    ///
    /// # Errors
    ///
    /// The world is never written, the blocks are refused as [`Worlds::set_blocks`] refuses
    /// them, or the plugin reaches over [`MAX_STORED_CHUNKS`] chunks in this tick.
    pub fn set_stored_blocks(
        &self,
        by: &Sender<'_>,
        world: Handle,
        blocks: Vec<([i32; 3], u32)>,
        updates: bool,
    ) -> Result<(), String> {
        let id = self.writable(world)?;
        let chunks: BTreeSet<ChunkPos> = blocks
            .iter()
            .map(|([x, _, z], _)| ChunkPos::of_block(*x, *z))
            .collect();
        let waiting: usize = {
            let q = self.queue.lock().map_err(|_| lock_err())?;
            q.ops
                .iter()
                .filter(|(k, _)| k.0 == by.plugin)
                .map(|(_, op)| match op {
                    Op::LoadStored { chunks, .. } => chunks.len(),
                    _ => 0,
                })
                .sum()
        };
        if waiting + chunks.len() > MAX_STORED_CHUNKS {
            return Err(format!(
                "a plugin reaches at most {MAX_STORED_CHUNKS} chunks with stored writes in one tick"
            ));
        }
        self.push(
            by,
            Op::LoadStored {
                world: id,
                chunks: chunks.into_iter().collect(),
            },
        )?;
        self.set_blocks(by, world, blocks, updates)
    }

    /// Asks to export a world.
    ///
    /// # Errors
    ///
    /// A path that may not be written, a schematic without a box, or an export of this plugin
    /// or to this path that still runs.
    pub fn export(
        &self,
        by: &Sender<'_>,
        world: Handle,
        request: ExportRequest,
    ) -> Result<(), String> {
        let world = self.known(world)?;
        if request.format == ExportFormat::Schem && request.region.is_none() {
            return Err("a schematic needs a region".to_owned());
        }
        check_template_path(&request.path)?;
        let mut storage = self.storage.lock().map_err(|_| lock_err())?;
        let busy = storage.exports.iter().any(|(path, e)| {
            e.result.is_none() && (e.plugin == by.plugin || *path == request.path)
        });
        if busy {
            return Err("an export of this plugin or to this path still runs".to_owned());
        }
        storage.exports.retain(|_, e| e.plugin != by.plugin);
        storage.exports.insert(
            request.path.clone(),
            Export {
                plugin: by.plugin.to_owned(),
                result: None,
            },
        );
        drop(storage);
        self.push(by, Op::Export { world, request })
    }

    /// Whether the export of this plugin to `path` is written.
    ///
    /// # Errors
    ///
    /// Why it failed, or that the plugin has no export to `path`.
    pub fn export_status(&self, by: &Sender<'_>, path: &str) -> Result<bool, String> {
        let storage = self.storage.lock().map_err(|_| lock_err())?;
        match storage.exports.get(path).filter(|e| e.plugin == by.plugin) {
            None => Err(format!("no export to `{path}`")),
            Some(Export { result: None, .. }) => Ok(false),
            Some(Export {
                result: Some(result),
                ..
            }) => result.clone().map(|()| true),
        }
    }

    /// Records how the export to `path` ended.
    pub(crate) fn finish_export(&self, path: &str, result: Result<(), String>) {
        let Ok(mut storage) = self.storage.lock() else {
            return;
        };
        let export = storage.exports.get_mut(path);
        let plugin = export.as_ref().map_or("", |e| e.plugin.as_str());
        match &result {
            Ok(()) => {
                if let Some(path) = logs::quote(plugin, Quote::Report, path) {
                    tracing::info!(file.path = %path, "world exported");
                }
            }
            Err(why) => {
                if logs::admits(plugin, Quote::Refusal) {
                    tracing::error!(
                        file.path = %logs::cut(path),
                        exception.message = %logs::cut(why),
                        "the world was not exported"
                    );
                }
            }
        }
        if let Some(e) = export {
            e.result = Some(result);
        }
    }
}
