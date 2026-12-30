//! What the packs and the vanilla data give together: the tags, the recipes and what the packs
//! change of the loot and advancement files. Every reader
//! takes them from here, so that all see the same
//! ([ADR-0708](../../../docs/adr/ADR-0708-data-packs-give-what-vanilla-reloads.md)).

use std::collections::{BTreeMap, hash_map::DefaultHasher};
use std::hash::{Hash as _, Hasher as _};
use std::io;
use std::path::Path;

use serde_json::Value;

use crate::Packs;
use crate::changes::{Changes, Kind, Loot};
use crate::classify::{File, classify};
use crate::tags::{Builder, Tags, valid};

/// The longest tag, recipe, loot or advancement file of a pack that is read.
pub(crate) const MAX_DOCUMENT: u64 = 1 << 20;

/// One recipe file. It is kept as text and read again when the recipes are built, because the
/// trees of all recipe files take many times the memory of their text.
#[derive(Debug)]
pub struct Document {
    /// What the file says, which was read as JSON once.
    pub text: Box<str>,
    /// Whether a pack gave it. A reader leaves out one of these that it cannot read.
    pub pack: bool,
}

impl Document {
    /// What the file says.
    ///
    /// # Errors
    ///
    /// When `text` is no JSON, which a file that was read is not.
    pub fn json(&self) -> serde_json::Result<Value> {
        serde_json::from_str(&self.text)
    }
}

/// The JSON of a file, and the text that it was read from.
fn read(bytes: Vec<u8>) -> Result<(Value, Box<str>), String> {
    let text = String::from_utf8(bytes).map_err(|e| e.to_string())?;
    let json = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    Ok((json, text.into_boxed_str()))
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
    /// What the packs change of the advancements, which their reader takes from vanilla itself.
    pub advancements: Changes,
    /// The files of the biomes that packs and plugins add, by ID, which whoever adds them
    /// fills in: their environment attributes are read where they are.
    pub added_biomes: BTreeMap<String, Value>,
    /// The files of the enchantments that are added, by ID, filled in the same way: a fight
    /// reads their effects.
    pub added_enchantments: BTreeMap<String, Value>,
    /// The files of the added damage types, filled in the same way.
    pub added_damage_types: BTreeMap<String, Value>,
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
pub(crate) struct Reading {
    pub(crate) tags: Builder,
    recipes: BTreeMap<String, Document>,
    loot: Loot,
    advancements: Changes,
    /// Of what the packs gave; 0 while they gave nothing.
    digest: u64,
}

impl Reading {
    pub(crate) fn vanilla(&mut self, version: &Path, packs: &Packs) -> io::Result<()> {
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
            let bad = |why: String| io::Error::other(format!("{}: {why}", path.display()));
            let (json, text) = read(std::fs::read(path)?).map_err(bad)?;
            match file {
                File::Tag { registry, id } => {
                    self.tags.vanilla(registry, id, &json).map_err(bad)?;
                }
                File::Recipe { id } => {
                    self.recipes.insert(id, Document { text, pack: false });
                }
                File::Changed { .. } => {}
            }
        }
        self.hidden_changes(version, packs)
    }

    fn changes(&mut self, kind: Kind) -> &mut Changes {
        match kind {
            Kind::Table => &mut self.loot.tables,
            Kind::Predicate => &mut self.loot.predicates,
            Kind::Modifier => &mut self.loot.modifiers,
            Kind::IntProvider => &mut self.loot.int_providers,
            Kind::FloatProvider => &mut self.loot.float_providers,
            Kind::Advancement => &mut self.advancements,
        }
    }

    /// The vanilla loot and advancement files that a filter hides. Their readers read the rest.
    fn hidden_changes(&mut self, version: &Path, packs: &Packs) -> io::Result<()> {
        let mut files = Vec::new();
        for folder in Kind::folders() {
            let name = format!("data/minecraft/{folder}");
            walk(&version.join(&name), &name, &mut files)?;
        }
        for (name, _) in files.iter().filter(|(name, _)| packs.hides(name)) {
            if let Some(File::Changed { kind, id }) = classify(name) {
                self.changes(kind).insert(id, None);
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
    pub(crate) fn mix(&mut self, name: &str, bytes: Option<&Vec<u8>>) {
        let mut hasher = DefaultHasher::new();
        (self.digest, name, bytes).hash(&mut hasher);
        self.digest = hasher.finish().max(1);
    }

    pub(crate) fn finish(self) -> Content {
        Content {
            tags: self.tags.finish(self.digest),
            recipes: self.recipes,
            loot: self.loot,
            advancements: self.advancements,
            added_biomes: BTreeMap::new(),
            added_enchantments: BTreeMap::new(),
            added_damage_types: BTreeMap::new(),
        }
    }

    pub(crate) fn pack(
        &mut self,
        name: &str,
        found: io::Result<Vec<u8>>,
        known: &dyn Fn(&str, &str) -> bool,
    ) {
        let Some(file) = classify(name) else {
            return;
        };
        // The digest stands for the tags and recipes, which the other files do not change.
        if !matches!(file, File::Changed { .. }) {
            self.mix(name, found.as_ref().ok());
        }
        let (File::Tag { id, .. } | File::Recipe { id } | File::Changed { id, .. }) = &file;
        if !valid(id) {
            left_out(name, "its name is no ID");
            return;
        }
        match (file, found.map_err(|e| e.to_string()).and_then(read)) {
            (File::Tag { registry, id }, Ok((json, _))) => {
                if let Err(why) = self.tags.pack(registry, id, &json, known) {
                    left_out(name, &why);
                }
            }
            (File::Recipe { id }, Ok((_, text))) => {
                self.recipes.insert(id, Document { text, pack: true });
            }
            (File::Changed { kind, id }, Ok((json, _))) => {
                self.changes(kind).insert(id, Some(json));
            }
            (file, Err(why)) => {
                left_out(name, &why);
                // What a broken file replaces does not come back.
                match file {
                    File::Recipe { id } => {
                        self.recipes.remove(&id);
                    }
                    File::Changed { kind, id } => {
                        self.changes(kind).insert(id, None);
                    }
                    File::Tag { .. } => {}
                }
            }
        }
    }
}

impl Content {
    /// Reads the tags, recipes and the changes of the other files of `version`, a folder such as `data/vanilla/26.4.1`, with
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
        Ok(Self::load_with(version, packs, known, &[])?.0)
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
