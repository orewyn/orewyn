//! The vanilla data that loot reads besides the tables: tags, items,
//! enchantments and smelting recipes.

mod enchantments;
mod items;
mod recipes;
mod tags;

use std::path::{Path, PathBuf};

use orewyn_datapack::Content;
use serde_json::Value;

use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::Id;

pub(crate) use enchantments::Enchantments;
pub(crate) use items::Items;
pub(crate) use recipes::Smelting;
pub(crate) use tags::{Registry, Tags};

/// FNV-1a of a name. Lookups on the roll path compare one integer instead of
/// long strings with the same prefix.
pub(crate) fn key(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// The data of one vanilla version that loot reads besides its tables.
#[derive(Debug)]
pub struct LootData {
    pub(crate) tags: Tags,
    pub(crate) items: Items,
    pub(crate) enchantments: Enchantments,
    pub(crate) smelting: Smelting,
}

impl LootData {
    /// The data under `vanilla_dir`, which is `data/vanilla/<version>`, with the tags and
    /// recipes of `content`.
    ///
    /// # Errors
    /// When a folder or file is missing or has an unexpected shape.
    pub fn load(vanilla_dir: &Path, content: &Content) -> Result<Self, LootError> {
        crate::extraction::check(vanilla_dir)?;
        let tags = Tags::of(&content.tags);
        Ok(Self {
            items: Items::load(vanilla_dir)?,
            enchantments: Enchantments::load(vanilla_dir, &tags)?,
            smelting: Smelting::of(content, &tags)?,
            tags,
        })
    }
}

/// Every JSON file under `dir` as its ID (`minecraft:<path without .json>`) and
/// content, in path order.
pub(crate) fn read_folder(dir: &Path) -> Result<Vec<(Id, Value)>, LootError> {
    let mut files = Vec::new();
    list(dir, &mut files)?;
    files.sort();
    files.iter().map(|path| read(dir, path)).collect()
}

fn read(dir: &Path, path: &Path) -> Result<(Id, Value), LootError> {
    let text = std::fs::read(path).map_err(|source| LootError::Read {
        path: path.to_owned(),
        source,
    })?;
    let value = serde_json::from_slice(&text).map_err(|source| LootError::Parse {
        path: path.to_owned(),
        source,
    })?;
    let relative = path.strip_prefix(dir).unwrap_or(path).with_extension("");
    let name = relative.to_string_lossy().replace('\\', "/");
    Ok((Id::from(format!("minecraft:{name}")), value))
}

fn list(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), LootError> {
    let error = |source| LootError::Read {
        path: dir.to_owned(),
        source,
    };
    for entry in std::fs::read_dir(dir).map_err(error)? {
        let path = entry.map_err(error)?.path();
        if path.is_dir() {
            list(&path, out)?;
        } else if path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
    Ok(())
}
