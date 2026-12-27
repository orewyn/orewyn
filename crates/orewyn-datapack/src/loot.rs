//! What the packs change of the loot files: the tables, predicates and item modifiers.

use std::collections::BTreeMap;

use serde_json::Value;

/// A kind of loot file.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Kind {
    Table,
    Predicate,
    Modifier,
}

const FOLDERS: [(&str, Kind); 3] = [
    ("loot_table", Kind::Table),
    ("predicate", Kind::Predicate),
    ("item_modifier", Kind::Modifier),
];

impl Kind {
    /// The kind of the file `<folder>/<name>`, and the name.
    pub(crate) fn of(file: &str) -> Option<(Self, &str)> {
        let (folder, name) = file.split_once('/')?;
        let kind = FOLDERS.iter().find(|(f, _)| *f == folder)?.1;
        Some((kind, name))
    }

    /// The folders of every kind.
    pub(crate) fn folders() -> impl Iterator<Item = &'static str> {
        FOLDERS.iter().map(|(folder, _)| *folder)
    }
}

/// The files of one kind that differ from vanilla's, by ID. `None` where a filter hides the
/// file, or the file of the highest pack cannot be read: there is nothing under that ID.
pub type Changes = BTreeMap<String, Option<Value>>;

/// What the packs change of the loot files.
#[derive(Debug, Default)]
pub struct Loot {
    /// The tables of `loot_table/`.
    pub tables: Changes,
    /// The named conditions of `predicate/`.
    pub predicates: Changes,
    /// The named functions of `item_modifier/`.
    pub modifiers: Changes,
}

impl Loot {
    pub(crate) fn of(&mut self, kind: Kind) -> &mut Changes {
        match kind {
            Kind::Table => &mut self.tables,
            Kind::Predicate => &mut self.predicates,
            Kind::Modifier => &mut self.modifiers,
        }
    }
}
