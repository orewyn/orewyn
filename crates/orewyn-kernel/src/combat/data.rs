//! Loading the combat numbers that `data/vanilla` has.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::enchant::EnchantmentValues;
use super::source::{DamageKind, DamageTag, DamageType, Scaling};

/// Why the combat data could not be loaded.
#[derive(Debug, thiserror::Error)]
pub enum DataError {
    /// The data was extracted by another version of `extract-data`.
    #[error(transparent)]
    Stale(#[from] crate::extraction::Stale),
    /// A file or directory could not be read.
    #[error("cannot read {path}: {source}")]
    Read {
        /// The path that failed.
        path: PathBuf,
        /// The cause.
        source: std::io::Error,
    },
    /// A file has a shape the loader does not know.
    #[error("unexpected content in {path}: {what}")]
    Content {
        /// The file.
        path: PathBuf,
        /// What is wrong.
        what: String,
    },
}

/// The damage types, their tags and the enchantment values.
#[derive(Debug, Clone)]
pub struct CombatData {
    types: Vec<DamageType>,
    /// The values of the enchantments that combat reads.
    pub enchantments: EnchantmentValues,
}

impl CombatData {
    /// Loads from a version directory, such as `data/vanilla/26.4.1`.
    ///
    /// # Errors
    ///
    /// A missing file or an unknown shape.
    pub fn load(version_dir: &Path) -> Result<Self, DataError> {
        let content = orewyn_datapack::Content::vanilla(version_dir);
        let content = content.map_err(|source| DataError::Read {
            path: version_dir.to_owned(),
            source,
        })?;
        Self::load_with(version_dir, &content)
    }

    /// Like [`load`](Self::load), with the tags of `content` and the enchantments and
    /// damage types that it adds.
    ///
    /// # Errors
    ///
    /// As [`load`](Self::load).
    pub fn load_with(
        version_dir: &Path,
        content: &orewyn_datapack::Content,
    ) -> Result<Self, DataError> {
        crate::extraction::check(version_dir)?;
        let root = version_dir.join("data/minecraft");
        let added = &content.added_enchantments;
        Ok(Self {
            types: load_types(&root, content)?,
            enchantments: EnchantmentValues::load(&root.join("enchantment"), added)?,
        })
    }

    /// The type with this ID, with or without `minecraft:`.
    #[must_use]
    pub fn kind(&self, id: &str) -> Option<DamageKind> {
        let name = id.strip_prefix("minecraft:").unwrap_or(id);
        let index = self
            .types
            .binary_search_by(|t| t.name.as_str().cmp(name))
            .ok()?;
        u16::try_from(index).ok().map(DamageKind)
    }

    /// The type of a kind that this value gave out.
    #[must_use]
    pub fn damage_type(&self, kind: DamageKind) -> Option<&DamageType> {
        self.types.get(usize::from(kind.0))
    }

    /// Whether the kind has the tag.
    #[must_use]
    pub fn is(&self, kind: DamageKind, tag: DamageTag) -> bool {
        self.damage_type(kind).is_some_and(|t| t.has(tag))
    }
}

pub(super) fn read_json(path: &Path) -> Result<Value, DataError> {
    let text = fs::read_to_string(path).map_err(|source| DataError::Read {
        path: path.to_owned(),
        source,
    })?;
    serde_json::from_str(&text).map_err(|e| content(path, e.to_string()))
}

pub(super) fn content(path: &Path, what: impl Into<String>) -> DataError {
    DataError::Content {
        path: path.to_owned(),
        what: what.into(),
    }
}

/// Vanilla's types and the added ones, in the order of their names.
fn load_types(root: &Path, added: &orewyn_datapack::Content) -> Result<Vec<DamageType>, DataError> {
    let dir = root.join("damage_type");
    let failed = |source| DataError::Read {
        path: dir.clone(),
        source,
    };
    let mut names = BTreeSet::new();
    for entry in fs::read_dir(&dir).map_err(failed)? {
        let file = entry.map_err(failed)?.file_name();
        if let Some(name) = file.to_string_lossy().strip_suffix(".json") {
            names.insert(name.to_owned());
        }
    }
    let mut types = names
        .into_iter()
        .map(|name| {
            let path = dir.join(format!("{name}.json"));
            parse_type(&path, &read_json(&path)?, name)
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (id, file) in &added.added_damage_types {
        types.push(parse_type(Path::new(id), file, id.clone())?);
    }
    types.sort_by(|a, b| a.name.cmp(&b.name));
    for &(tag, file) in DamageTag::ALL {
        let members = added.tags.members("damage_type", file);
        let members = members.ok_or_else(|| content(&dir, format!("there is no tag {file}")))?;
        let members: BTreeSet<&str> = members
            .iter()
            .map(|m| m.strip_prefix("minecraft:").unwrap_or(m))
            .collect();
        for t in types
            .iter_mut()
            .filter(|t| members.contains(t.name.as_str()))
        {
            t.tags |= 1 << tag as u32;
        }
    }
    Ok(types)
}

fn parse_type(path: &Path, json: &Value, name: String) -> Result<DamageType, DataError> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "vanilla reads it as a float"
    )]
    let exhaustion = json["exhaustion"]
        .as_f64()
        .ok_or_else(|| content(path, "no exhaustion"))? as f32;
    let scaling = match json["scaling"].as_str() {
        Some("never") => Scaling::Never,
        Some("when_caused_by_living_non_player") => Scaling::WhenCausedByLivingNonPlayer,
        Some("always") => Scaling::Always,
        other => return Err(content(path, format!("scaling {other:?}"))),
    };
    let message_id = json["message_id"]
        .as_str()
        .ok_or_else(|| content(path, "no message_id"))?
        .to_owned();
    Ok(DamageType {
        name,
        message_id,
        exhaustion,
        scaling,
        tags: 0,
    })
}
