use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::vanilla::progress::{Error, Id};

/// A registry whose tags advancement conditions can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum TagKind {
    /// `#...` in an item list.
    Item,
    /// Block tags.
    Block,
    /// Entity type tags.
    EntityType,
    /// Damage type tags.
    DamageType,
    /// Biome tags.
    Biome,
    /// Registries without tags, such as recipes or loot tables.
    None,
}

impl TagKind {
    const DIRS: [(Self, &'static str); 5] = [
        (Self::Item, "item"),
        (Self::Block, "block"),
        (Self::EntityType, "entity_type"),
        (Self::DamageType, "damage_type"),
        (Self::Biome, "worldgen/biome"),
    ];
}

/// Tags with nested tags resolved.
#[derive(Debug, Default)]
pub struct Tags(BTreeMap<(TagKind, Id), BTreeSet<Id>>);

impl Tags {
    /// Reads the tags under `dir`, which is `data/minecraft/tags` of an extraction.
    ///
    /// # Errors
    ///
    /// Fails when a tag file cannot be read, is not a tag, or includes itself.
    pub fn load(dir: &Path) -> Result<Self, Error> {
        let mut raw = BTreeMap::new();
        for (kind, sub) in TagKind::DIRS {
            read_dir(&dir.join(sub), "", &mut |name, value| {
                raw.insert((kind, Id::parse(name)?), value);
                Ok(())
            })?;
        }
        let mut tags = Self::default();
        for key in raw.keys() {
            let set = expand(&raw, key, &mut Vec::new())?;
            tags.0.insert(key.clone(), set);
        }
        Ok(tags)
    }

    /// Adds a tag, for plugin data and tests.
    pub fn insert(&mut self, kind: TagKind, tag: Id, members: BTreeSet<Id>) {
        self.0.insert((kind, tag), members);
    }

    /// The members of a tag; `None` when the tag is not known.
    #[must_use]
    pub fn get(&self, kind: TagKind, tag: &Id) -> Option<&BTreeSet<Id>> {
        self.0.get(&(kind, tag.clone()))
    }
}

type Raw = BTreeMap<(TagKind, Id), Value>;

fn expand(raw: &Raw, key: &(TagKind, Id), seen: &mut Vec<Id>) -> Result<BTreeSet<Id>, Error> {
    let bad = |reason: &str| Error::invalid(format!("tag {}", key.1), reason);
    if seen.contains(&key.1) {
        return Err(bad("includes itself"));
    }
    let values = raw
        .get(key)
        .and_then(|v| v.get("values"))
        .and_then(Value::as_array)
        .ok_or_else(|| bad("missing, or has no `values`"))?;
    seen.push(key.1.clone());
    let mut out = BTreeSet::new();
    for value in values {
        let name = value
            .as_str()
            .or_else(|| value.get("id").and_then(Value::as_str))
            .ok_or_else(|| bad("a value is not an identifier"))?;
        match name.strip_prefix('#') {
            Some(tag) => out.extend(expand(raw, &(key.0, Id::parse(tag)?), seen)?),
            None => {
                out.insert(Id::parse(name)?);
            }
        }
    }
    seen.pop();
    Ok(out)
}

/// Calls `f` with the name and JSON of every `.json` file under `dir`, in name order.
/// A missing directory is empty.
pub(crate) fn read_dir(
    dir: &Path,
    prefix: &str,
    f: &mut dyn FnMut(&str, Value) -> Result<(), Error>,
) -> Result<(), Error> {
    let io = |source| Error::Io {
        path: dir.to_owned(),
        source,
    };
    if !dir.is_dir() {
        return Ok(());
    }
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(io)?
        .map(|e| e.map(|e| e.path()))
        .collect::<Result<_, _>>()
        .map_err(io)?;
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            read_dir(&path, &format!("{prefix}{name}/"), f)?;
        } else if let Some(stem) = name.strip_suffix(".json") {
            let text = fs::read_to_string(&path).map_err(|source| Error::Io {
                path: path.clone(),
                source,
            })?;
            let value = serde_json::from_str(&text).map_err(|source| Error::Json {
                context: path.display().to_string(),
                source,
            })?;
            f(&format!("{prefix}{stem}"), value)?;
        }
    }
    Ok(())
}
