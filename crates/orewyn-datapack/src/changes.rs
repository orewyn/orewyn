//! What the packs change of the files that their readers take from vanilla themselves: the
//! loot tables, predicates, item modifiers and advancements.

use std::collections::BTreeMap;

use serde_json::Value;

/// A kind of such a file.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Kind {
    Table,
    Predicate,
    Modifier,
    IntProvider,
    FloatProvider,
    Advancement,
}

const FOLDERS: [(&str, Kind); 6] = [
    ("context_int_provider", Kind::IntProvider),
    ("context_float_provider", Kind::FloatProvider),
    ("loot_table", Kind::Table),
    ("predicate", Kind::Predicate),
    ("item_modifier", Kind::Modifier),
    ("advancement", Kind::Advancement),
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
    /// The number providers of `context_int_provider/`.
    pub int_providers: Changes,
    /// The number providers of `context_float_provider/`.
    pub float_providers: Changes,
}
