//! Loading every vanilla table.

use std::collections::BTreeMap;
use std::path::Path;

use orewyn_datapack::Content;
use serde_json::Value;

use crate::vanilla::loot::condition::Predicates;
use crate::vanilla::loot::data::{LootData, read_folder};
use crate::vanilla::loot::entry::{Entry, Kind, LootTable, Node};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::item::Id;
use crate::vanilla::loot::parse::Parser;
use crate::vanilla::loot::roll::Roller;

/// Every loot table of one vanilla version, with the data the tables name.
#[derive(Debug)]
pub struct LootTables {
    pub(crate) data: LootData,
    pub(crate) tables: Vec<LootTable>,
    pub(crate) index: BTreeMap<Id, usize>,
    pub(crate) predicates: BTreeMap<Id, Value>,
}

impl LootTables {
    /// Reads `vanilla_dir/data/minecraft/loot_table/` and what it names, where
    /// `vanilla_dir` is `data/vanilla/<version>`.
    ///
    /// # Errors
    /// When a file is missing or wrong, or uses something the engine does not
    /// implement: nothing is skipped.
    pub fn load(vanilla_dir: &Path) -> Result<Self, LootError> {
        let content = Content::vanilla(vanilla_dir).map_err(|source| LootError::Read {
            path: vanilla_dir.to_owned(),
            source,
        })?;
        Self::load_with(vanilla_dir, &content)
    }

    /// Like [`load`](Self::load), with the tags and recipes of `content`.
    ///
    /// # Errors
    /// As [`load`](Self::load).
    pub fn load_with(vanilla_dir: &Path, content: &Content) -> Result<Self, LootError> {
        let data = LootData::load(vanilla_dir, content)?;
        let minecraft = vanilla_dir.join("data/minecraft");
        let predicates = read_folder(&minecraft.join("predicate"))?;
        let files = read_folder(&minecraft.join("loot_table"))?;
        Self::from_json(data, predicates, &files)
    }

    pub(crate) fn from_json(
        data: LootData,
        predicates: Vec<(Id, Value)>,
        files: &[(Id, Value)],
    ) -> Result<Self, LootError> {
        let index: BTreeMap<Id, usize> = files
            .iter()
            .enumerate()
            .map(|(i, (name, _))| (Id::clone(name), i))
            .collect();
        let predicates: BTreeMap<Id, Value> = predicates.into_iter().collect();
        let parser = Parser {
            predicates: Predicates::new(predicates.clone(), &data),
            tables: index,
        };
        let parsed = files.iter().map(|(name, file)| parser.table(name, file));
        let tables: Vec<LootTable> = parsed.collect::<Result<_, _>>()?;
        let index = parser.tables;
        no_cycles(&tables)?;
        Ok(Self {
            data,
            tables,
            index,
            predicates,
        })
    }

    /// The table `id`, such as `minecraft:blocks/stone`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&LootTable> {
        self.index.get(id).and_then(|i| self.tables.get(*i))
    }

    /// Every table: the loaded ones in ID order, then the added ones.
    pub fn iter(&self) -> impl Iterator<Item = &LootTable> {
        self.tables
            .iter()
            .filter(|t| self.index.contains_key(&t.id))
    }

    /// A roller over these tables. Keep it to reuse its buffers.
    #[must_use]
    pub fn roller(&self) -> Roller<'_> {
        Roller::new(self)
    }
}

/// Rejects a table that reaches itself, which would recurse without end.
fn no_cycles(tables: &[LootTable]) -> Result<(), LootError> {
    let mut done = vec![false; tables.len()];
    for at in 0..tables.len() {
        visit(tables, at, &mut Vec::new(), &mut done)?;
    }
    Ok(())
}

/// Rejects the table at `at` when it reaches itself.
pub(crate) fn no_cycle_at(tables: &[LootTable], at: usize) -> Result<(), LootError> {
    visit(tables, at, &mut Vec::new(), &mut vec![false; tables.len()])
}

fn visit(
    tables: &[LootTable],
    at: usize,
    path: &mut Vec<usize>,
    done: &mut [bool],
) -> Result<(), LootError> {
    let Some(table) = tables.get(at) else {
        return Ok(());
    };
    if path.contains(&at) {
        return Err(LootError::invalid(&table.id, "the table contains itself"));
    }
    if done.get(at) == Some(&true) {
        return Ok(());
    }
    path.push(at);
    for next in references(table) {
        visit(tables, next, path, done)?;
    }
    path.pop();
    if let Some(flag) = done.get_mut(at) {
        *flag = true;
    }
    Ok(())
}

fn references(table: &LootTable) -> Vec<usize> {
    let mut out = Vec::new();
    let mut open: Vec<&Entry> = table.pools.iter().flat_map(|p| &p.entries).collect();
    while let Some(entry) = open.pop() {
        match &entry.node {
            Node::Composite(_, children) => open.extend(children),
            Node::Leaf(leaf) => match &leaf.kind {
                Kind::Table(at) => out.push(*at),
                Kind::Inline(inner) => out.extend(references(inner)),
                _ => {}
            },
        }
    }
    out
}
