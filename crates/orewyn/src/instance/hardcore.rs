//! Which worlds are hardcore: those of the config, and those whose `level.dat` says so.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::Context;

use crate::config::{Config, WorldDef};
use crate::model::WorldSet;
use crate::storage::anvil::WorldFolder;

/// Whether the flag of the config is written into the save.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Save {
    /// A running instance keeps it, unless the world is read-only.
    Write,
    /// A replay writes nothing.
    Keep,
}

/// Fills in the hardcore worlds of the set. Worlds that share a save are hardcore together.
///
/// # Errors
///
/// A `level.dat` cannot be read or written.
pub(crate) fn mark(config: &Config, set: &mut WorldSet, save: Save) -> anyhow::Result<()> {
    let worlds = &config.worlds.worlds;
    let marked = worlds.iter().filter(|w| w.hardcore);
    set.hardcore = marked.map(|w| w.id.clone()).collect();
    // Only an Anvil save has a `level.dat`.
    let anvil = |w: &&WorldDef| w.storage.as_deref() == Some("vanilla:anvil");
    let mut folders: BTreeMap<PathBuf, Vec<&WorldDef>> = BTreeMap::new();
    for w in worlds.iter().filter(anvil) {
        let path = Path::new(&w.path).components().collect();
        folders.entry(path).or_default().push(w);
    }
    for (path, shared) in folders {
        let level = WorldFolder::new(&path);
        let read = || format!("the hardcore flag of {}", path.display());
        let saved = level.read_hardcore().with_context(read)?;
        let configured = shared.iter().any(|w| w.hardcore);
        let writable = shared.iter().all(|w| !w.read_only);
        if configured && !saved && writable && save == Save::Write {
            level.write_hardcore().with_context(read)?;
        }
        if configured || saved {
            set.hardcore.extend(shared.iter().map(|w| w.id.clone()));
        }
    }
    Ok(())
}
