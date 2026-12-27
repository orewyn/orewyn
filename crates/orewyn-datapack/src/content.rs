//! What the packs and the vanilla data give together: the tags, the recipes and what the packs
//! change of the loot files. Every reader
//! takes them from here, so that all see the same
//! ([ADR-0708](../../../docs/adr/ADR-0708-data-packs-give-what-vanilla-reloads.md)).

use std::collections::{BTreeMap, hash_map::DefaultHasher};
use std::hash::{Hash as _, Hasher as _};
use std::io;
use std::path::Path;

use serde_json::Value;

use crate::Packs;
use crate::loot::{Kind, Loot};
use crate::tags::{Builder, Tags, valid};

/// The longest tag, recipe or loot file of a pack that is read.
const MAX_DOCUMENT: u64 = 1 << 20;

/// One recipe file.
#[derive(Debug)]
pub struct Document {
    /// What the file says.
    pub json: Value,
    /// Whether a pack gave it. A reader leaves out one of these that it cannot read.
    pub pack: bool,
}

/// The tags and recipes of the vanilla data with the packs on top.
#[derive(Debug, Default)]
pub struct Content {
    /// The tags of every registry.
    pub tags: Tags,
    /// The recipes by ID.
    pub recipes: BTreeMap<String, Document>,
    /// What the packs change of the loot files, which their reader takes from vanilla itself.
    pub loot: Loot,
}

/// What a file `data/<namespace>/<folder>/<name>.json` holds.
enum File {
    Tag { registry: String, id: String },
    Recipe { id: String },
    Loot { kind: Kind, id: String },
}

fn classify(path: &str) -> Option<File> {
    let rest = path.strip_prefix("data/")?.strip_suffix(".json")?;
    let (namespace, rest) = rest.split_once('/')?;
    if let Some(name) = rest.strip_prefix("recipe/") {
        let id = format!("{namespace}:{name}");
        return Some(File::Recipe { id });
    }
    if let Some((kind, name)) = Kind::of(rest) {
        let id = format!("{namespace}:{name}");
        return Some(File::Loot { kind, id });
    }
    let rest = rest.strip_prefix("tags/")?;
    // `worldgen/biome` is one registry of two folders.
    let folders = if rest.starts_with("worldgen/") { 2 } else { 1 };
    let at = rest.match_indices('/').nth(folders - 1)?.0;
    let (registry, name) = (rest.get(..at)?, rest.get(at + 1..)?);
    // The tags of functions name functions, which have their own reader.
    (registry != "function").then(|| File::Tag {
        registry: registry.to_owned(),
        id: format!("{namespace}:{name}"),
    })
}

/// The `.json` files under `dir`, each named `prefix/<path>`, in name order.
fn walk(dir: &Path, prefix: &str, out: &mut Vec<(String, std::path::PathBuf)>) -> io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries = std::fs::read_dir(dir)?
        .map(|e| Ok(e?.path()))
        .collect::<io::Result<Vec<_>>>()?;
    entries.sort();
    for path in entries {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let name = format!("{prefix}/{name}");
        if path.is_dir() {
            walk(&path, &name, out)?;
        } else {
            out.push((name, path));
        }
    }
    Ok(())
}

fn left_out(file: &str, why: &str) {
    tracing::warn!(
        file.path = %file,
        exception.message = %why,
        "a file of a data pack is left out"
    );
}

#[derive(Default)]
struct Reading {
    tags: Builder,
    recipes: BTreeMap<String, Document>,
    loot: Loot,
    /// Of what the packs gave; 0 while they gave nothing.
    digest: u64,
}

impl Reading {
    fn vanilla(&mut self, version: &Path, packs: &Packs) -> io::Result<()> {
        let mut files = Vec::new();
        for folder in ["tags", "recipe"] {
            let name = format!("data/minecraft/{folder}");
            walk(&version.join(&name), &name, &mut files)?;
        }
        for (name, path) in &files {
            let Some(file) = classify(name) else {
                continue;
            };
            if packs.hides(name) {
                self.hide(name, file);
                continue;
            }
            let json = serde_json::from_slice(&std::fs::read(path)?);
            let bad = |why: String| io::Error::other(format!("{}: {why}", path.display()));
            let json: Value = json.map_err(|e| bad(e.to_string()))?;
            match file {
                File::Tag { registry, id } => {
                    self.tags.vanilla(registry, id, &json).map_err(bad)?;
                }
                File::Recipe { id } => {
                    self.recipes.insert(id, Document { json, pack: false });
                }
                File::Loot { .. } => {}
            }
        }
        self.hidden_loot(version, packs)
    }

    /// The vanilla loot files that a filter hides. Their reader reads the rest.
    fn hidden_loot(&mut self, version: &Path, packs: &Packs) -> io::Result<()> {
        let mut files = Vec::new();
        for folder in Kind::folders() {
            let name = format!("data/minecraft/{folder}");
            walk(&version.join(&name), &name, &mut files)?;
        }
        for (name, _) in files.iter().filter(|(name, _)| packs.hides(name)) {
            if let Some(File::Loot { kind, id }) = classify(name) {
                self.loot.of(kind).insert(id, None);
            }
        }
        Ok(())
    }

    /// A filter hides the vanilla file `name`.
    fn hide(&mut self, name: &str, file: File) {
        self.mix(name, None);
        if let File::Tag { registry, id } = file {
            self.tags.hidden(registry, id);
        }
    }

    /// Takes a file that changes what vanilla gives into the digest.
    fn mix(&mut self, name: &str, bytes: Option<&Vec<u8>>) {
        let mut hasher = DefaultHasher::new();
        (self.digest, name, bytes).hash(&mut hasher);
        self.digest = hasher.finish().max(1);
    }

    fn pack(&mut self, name: &str, found: io::Result<Vec<u8>>, known: &dyn Fn(&str, &str) -> bool) {
        let Some(file) = classify(name) else {
            return;
        };
        // The digest stands for the tags and recipes, which loot files do not change.
        if !matches!(file, File::Loot { .. }) {
            self.mix(name, found.as_ref().ok());
        }
        let (File::Tag { id, .. } | File::Recipe { id } | File::Loot { id, .. }) = &file;
        if !valid(id) {
            left_out(name, "its name is no ID");
            return;
        }
        let json = found
            .map_err(|e| e.to_string())
            .and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string()));
        match (file, json) {
            (File::Tag { registry, id }, Ok(json)) => {
                if let Err(why) = self.tags.pack(registry, id, &json, known) {
                    left_out(name, &why);
                }
            }
            (File::Recipe { id }, Ok(json)) => {
                self.recipes.insert(id, Document { json, pack: true });
            }
            (File::Loot { kind, id }, Ok(json)) => {
                self.loot.of(kind).insert(id, Some(json));
            }
            (file, Err(why)) => {
                left_out(name, &why);
                // What a broken file replaces does not come back.
                match file {
                    File::Recipe { id } => {
                        self.recipes.remove(&id);
                    }
                    File::Loot { kind, id } => {
                        self.loot.of(kind).insert(id, None);
                    }
                    File::Tag { .. } => {}
                }
            }
        }
    }
}

impl Content {
    /// Reads the tags, recipes and loot changes of `version`, a folder such as `data/vanilla/26.4.1`, with
    /// those of `packs` on top. `known` says whether a registry, such as `block`, has an
    /// entry. A folder that is not there gives nothing.
    ///
    /// # Errors
    ///
    /// When a file of the vanilla data cannot be read. A broken file of a pack is named in
    /// the log and left out.
    pub fn load(
        version: &Path,
        packs: &Packs,
        known: &dyn Fn(&str, &str) -> bool,
    ) -> io::Result<Self> {
        let mut reading = Reading::default();
        reading.vanilla(version, packs)?;
        packs.each(
            |name| classify(name).is_some(),
            MAX_DOCUMENT,
            |name, found| reading.pack(name, found, known),
        );
        Ok(Self {
            tags: reading.tags.finish(reading.digest),
            recipes: reading.recipes,
            loot: reading.loot,
        })
    }

    /// The tags and recipes of the vanilla data alone.
    ///
    /// # Errors
    ///
    /// When a file of the vanilla data cannot be read.
    pub fn vanilla(version: &Path) -> io::Result<Self> {
        Self::load(version, &Packs::default(), &|_, _| true)
    }
}
