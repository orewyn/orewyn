//! `orewyn restore`: which copies of a backup go where, all of them or single worlds.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};

use super::{DATABASE, SAVED, databases, locks, service_source, sources};
use crate::config::{Cluster, Config};
use crate::storage::anvil::SessionLock;
use crate::storage::backup::{self, BackupSource, Held, Restored};

/// What of a backup a restore puts back. With nothing named, that is everything.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parts {
    /// The IDs of worlds.
    pub worlds: Vec<String>,
    /// The saved worlds of plugins.
    pub saved_worlds: bool,
    /// The plugin database.
    pub database: bool,
}

/// Puts what the backup `name` holds back. The instance must be stopped: the session lock of
/// each world folder is taken first, so a running one is refused. A world that is one file and
/// a database have no lock. On a service instance it is the storage of the service.
///
/// # Errors
///
/// No such backup, a world is in use, or a file cannot be moved or copied.
pub fn restore_backup(config: &Config, name: &str) -> anyhow::Result<Vec<Restored>> {
    restore_parts(config, name, &Parts::default(), |_| {})
}

/// [`restore_backup`] of `parts` alone. `say` is told, before anything changes, what else is in
/// the folder of a named part and so is restored with it.
///
/// # Errors
///
/// As [`restore_backup`]. A part that the backup does not hold, or that has no place in the
/// config, is refused, and so is a folder that now holds more than its copy does. Nothing is
/// changed then.
pub fn restore_parts(
    config: &Config,
    name: &str,
    parts: &Parts,
    say: impl FnMut(&str),
) -> anyhow::Result<Vec<Restored>> {
    // A service instance has no worlds or plugins, whatever its config says of them.
    let service = matches!(config.cluster, Cluster::Service { .. });
    let sources = if service {
        vec![service_source(&config.service.path)]
    } else {
        sources(config)
    };
    // Held until the end, so no instance opens a world meanwhile.
    let _locks = sources
        .iter()
        .flat_map(locks)
        .map(|path| SessionLock::acquire(&path))
        .collect::<Result<Vec<_>, _>>()?;
    let target = |id: &str| {
        if let Some(schema) = id.strip_prefix(DATABASE).filter(|_| !service) {
            let schema = schema.strip_prefix(':').map(str::to_owned);
            let all = databases(config, schema.into_iter().collect());
            let found = all.into_iter().find(|s| s.worlds.iter().any(|w| w == id));
            return found.map(|s| s.path);
        }
        let source = sources.iter().find(|s| s.worlds.iter().any(|w| w == id));
        source.map(|s| s.path.clone())
    };
    let context = || format!("restoring the backup `{name}`");
    let folder = &config.backup.folder;
    if *parts == Parts::default() {
        return backup::restore(folder, name, target).with_context(context);
    }
    if service {
        bail!("a service instance holds no worlds: restore the whole backup");
    }
    let held = backup::contents(folder, name).with_context(context)?;
    let choice = Choice {
        config,
        name,
        parts,
        held: &held,
        sources: &sources,
    };
    let places = choice.places(&target, say)?;
    backup::put_back(folder, name, places).with_context(context)
}

/// The parts of one restore, and what they are chosen from.
struct Choice<'a> {
    config: &'a Config,
    name: &'a str,
    parts: &'a Parts,
    held: &'a [Held],
    sources: &'a [BackupSource],
}

impl Choice<'_> {
    /// Each copy to put back and where. Every part is checked before the caller changes one.
    fn places(
        &self,
        target: &dyn Fn(&str) -> Option<PathBuf>,
        mut say: impl FnMut(&str),
    ) -> anyhow::Result<Vec<(Held, PathBuf)>> {
        let mut places: Vec<(Held, PathBuf)> = Vec::new();
        let mut add = |held: &Held, path: PathBuf| {
            if !places.iter().any(|(h, p)| h == held && *p == path) {
                places.push((held.clone(), path));
            }
        };
        let saved = self.parts.saved_worlds.then_some(SAVED);
        let worlds = self.parts.worlds.iter().map(String::as_str);
        let named: Vec<&str> = worlds.chain(saved).collect();
        for &id in &named {
            let what = describe(id);
            let copy = self
                .held
                .iter()
                .find(|h| !h.database && h.worlds.iter().any(|w| w == id));
            let Some(copy) = copy else {
                bail!("the backup `{}` does not hold {what}", self.name);
            };
            let Some(path) = target(id) else {
                bail!("{what} has no `path` in the config that a restore can write to");
            };
            self.holds_all_of(copy, &path)?;
            let others = self.others(&path, &named);
            if !others.is_empty() {
                let others = others.join(", ");
                say(&format!(
                    "restored with {what}, whose folder they share: {others}"
                ));
            }
            add(copy, path);
        }
        if self.parts.database {
            let copies: Vec<&Held> = self.held.iter().filter(|h| h.database).collect();
            if copies.is_empty() {
                bail!("the backup `{}` does not hold a database", self.name);
            }
            for copy in copies {
                let Some(path) = copy.worlds.iter().find_map(|id| target(id)) else {
                    bail!("the database of the backup has no place: `database.url` is no file");
                };
                add(copy, path);
            }
        }
        Ok(places)
    }

    /// A copy that lacks a world of the folder that it replaces would take that world away.
    fn holds_all_of(&self, copy: &Held, path: &Path) -> anyhow::Result<()> {
        let there = self.sources.iter().filter(|s| s.path == path);
        let lacking = there
            .flat_map(|s| &s.worlds)
            .find(|w| !copy.worlds.contains(w));
        if let Some(id) = lacking {
            bail!(
                "{} is now in the folder {}, and was not when the backup was made: restore the whole backup",
                describe(id),
                path.display()
            );
        }
        Ok(())
    }

    /// What is in the folder `path` and was not named, read-only worlds too.
    fn others(&self, path: &Path, named: &[&str]) -> Vec<String> {
        let mut there = BTreeSet::new();
        for world in &self.config.worlds.worlds {
            if !world.path.is_empty() && Path::new(&world.path).starts_with(path) {
                there.insert(world.id.as_str());
            }
        }
        let saved = &self.config.worlds.saved_folder;
        if !saved.is_empty() && Path::new(saved).starts_with(path) {
            there.insert(SAVED);
        }
        there.retain(|id| !named.contains(id));
        there.into_iter().map(describe).collect()
    }
}

fn describe(id: &str) -> String {
    if id == SAVED {
        "the saved worlds of plugins".to_owned()
    } else {
        format!("the world `{id}`")
    }
}
