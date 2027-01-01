//! What the tables are made from, before tags and data packs. A caller may keep it, so
//! that a later start opens none of the files
//! ([ADR-2971](../../../../docs/adr/ADR-2971-vanilla-tables-are-kept-in-a-prepared-binary-file.md)).

use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::vanilla::loot::data::{Items, read_folder};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::Id;
use crate::vanilla::loot::named::What;

/// The files of one folder: their IDs, and their documents as compact JSON text.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Folder(Vec<(Box<str>, Box<str>)>);

impl Folder {
    fn read(dir: &Path) -> Result<Self, LootError> {
        let files = read_folder(dir)?.into_iter();
        let files = files.map(|(id, json)| (Box::from(&*id), json.to_string().into()));
        Ok(Self(files.collect()))
    }

    /// The documents, in the order of the files.
    pub(crate) fn parse(self) -> Result<Vec<(Id, Value)>, LootError> {
        let parse = |(id, text): (Box<str>, Box<str>)| {
            let json = serde_json::from_str(&text);
            let json = json.map_err(|e| LootError::invalid(&id, e.to_string()))?;
            Ok((Id::from(id), json))
        };
        self.0.into_iter().map(parse).collect()
    }
}

/// The files of one vanilla version that the loot tables are made from.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootFiles {
    pub(crate) items: Items,
    pub(crate) enchantments: Folder,
    pub(crate) predicates: Folder,
    pub(crate) modifiers: Folder,
    pub(crate) int_providers: Folder,
    pub(crate) float_providers: Folder,
    pub(crate) tables: Folder,
}

impl LootFiles {
    /// Reads the files of `vanilla_dir`, which is `data/vanilla/<version>`.
    ///
    /// # Errors
    /// When a folder or file is missing or has an unexpected shape.
    pub fn read(vanilla_dir: &Path) -> Result<Self, LootError> {
        let minecraft = vanilla_dir.join("data/minecraft");
        let folder = |what: What| Folder::read(&minecraft.join(what.folder()));
        // Vanilla 26.4.1 has no item modifier of its own.
        let modifiers = if minecraft.join(What::Modifier.folder()).is_dir() {
            folder(What::Modifier)?
        } else {
            Folder::default()
        };
        Ok(Self {
            items: Items::load(vanilla_dir)?,
            enchantments: Folder::read(&minecraft.join("enchantment"))?,
            predicates: folder(What::Predicate)?,
            modifiers,
            int_providers: folder(What::IntProvider)?,
            float_providers: folder(What::FloatProvider)?,
            tables: Folder::read(&minecraft.join("loot_table"))?,
        })
    }
}
