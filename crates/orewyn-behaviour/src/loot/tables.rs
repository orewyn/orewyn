//! Loading every vanilla table.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use orewyn_datapack::{Changes, Content};
use serde_json::Value;

use crate::vanilla::loot::condition::Predicates;
use crate::vanilla::loot::data::LootData;
use crate::vanilla::loot::entry::{Entry, Kind, LootTable, Node};
use crate::vanilla::loot::error::LootError;
use crate::vanilla::loot::files::LootFiles;
use crate::vanilla::loot::item::Id;
use crate::vanilla::loot::named::{Library, What, left_out};
use crate::vanilla::loot::parse::Parser;
use crate::vanilla::loot::roll::{MAX_NESTING, Roller};

/// Every loot table of one vanilla version, with the data the tables name.
#[derive(Debug)]
pub struct LootTables {
    pub(crate) data: LootData,
    pub(crate) tables: Vec<LootTable>,
    pub(crate) index: BTreeMap<Id, usize>,
    pub(crate) library: Library,
    /// What a pack gives instead of vanilla's file, `None` where there is no table.
    pub(crate) changed: BTreeMap<Id, Option<Value>>,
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

    /// Like [`load`](Self::load), with the tags, recipes and loot files of `content`.
    ///
    /// # Errors
    /// As [`load`](Self::load). A file of a pack that is wrong is named in the log and left
    /// out instead.
    pub fn load_with(vanilla_dir: &Path, content: &Content) -> Result<Self, LootError> {
        crate::extraction::check(vanilla_dir)?;
        Self::from_files(LootFiles::read(vanilla_dir)?, content)
    }

    /// The tables of `files`, with the tags, recipes and loot files of `content`. The caller
    /// checks that the files fit this build.
    ///
    /// # Errors
    /// As [`load_with`](Self::load_with).
    pub fn from_files(files: LootFiles, content: &Content) -> Result<Self, LootError> {
        let data = LootData::of(files.items, files.enchantments.parse()?, content)?;
        let mut library = Library::default();
        library.vanilla(What::Predicate, files.predicates.parse()?);
        library.vanilla(What::Modifier, files.modifiers.parse()?);
        library.packs(What::Predicate, &content.loot.predicates);
        library.packs(What::Modifier, &content.loot.modifiers);
        library.vanilla(What::IntProvider, files.int_providers.parse()?);
        library.vanilla(What::FloatProvider, files.float_providers.parse()?);
        library.packs(What::IntProvider, &content.loot.int_providers);
        library.packs(What::FloatProvider, &content.loot.float_providers);
        Self::from_json(data, library, files.tables.parse()?, &content.loot.tables)
    }

    pub(crate) fn from_json(
        data: LootData,
        mut library: Library,
        files: Vec<(Id, Value)>,
        packs: &Changes,
    ) -> Result<Self, LootError> {
        check_named(&data, &mut library)?;
        let mut all: BTreeMap<Id, Option<Value>> =
            files.into_iter().map(|(n, f)| (n, Some(f))).collect();
        let changed: BTreeMap<Id, Option<Value>> = packs
            .iter()
            .map(|(n, f)| (Id::from(n.as_str()), f.clone()))
            .collect();
        all.extend(changed.iter().map(|(n, f)| (Id::clone(n), f.clone())));
        // A table that is left out keeps its place while the others are read, empty, so
        // that what names it gets nothing from it.
        let mut index: BTreeMap<Id, usize> = all.keys().map(Id::clone).zip(0..).collect();
        let mut parser = Parser {
            predicates: Predicates::new(&library, &data),
            tables: &index,
            charged: false,
        };
        let mut gone = BTreeSet::new();
        let mut tables = Vec::with_capacity(all.len());
        for (name, file) in &all {
            parser.charged = changed.contains_key(name);
            let parsed = file.as_ref().map(|file| {
                if parser.charged {
                    let cost = data.tags.cost(file);
                    parser.predicates.opening.budget.charge(cost, name)?;
                }
                parser.table(name, file)
            });
            tables.push(match parsed {
                Some(Ok(table)) => table,
                Some(Err(why)) if !changed.contains_key(name) => return Err(why),
                other => {
                    if let Some(Err(why)) = other {
                        left_out("loot_table", name, &why);
                    }
                    gone.insert(Id::clone(name));
                    LootTable::empty(Id::clone(name))
                }
            });
        }
        check_cycles(&tables, &index, &changed)?;
        index.retain(|name, _| !gone.contains(name));
        let changed = changed
            .into_iter()
            .map(|(n, f)| {
                let file = f.filter(|_| !gone.contains(&n));
                (n, file)
            })
            .collect();
        Ok(Self {
            data,
            tables,
            index,
            library,
            changed,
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

/// Parses every named file of the packs, so that a broken one is named in the log whether
/// a table names it or not.
fn check_named(data: &LootData, library: &mut Library) -> Result<(), LootError> {
    // One budget for all of them, so that the time that this takes is bounded too.
    let parser = Predicates::new(library, data);
    for (what, name) in library.of_packs() {
        match what {
            What::Predicate => drop(parser.named(name, name)?),
            What::Modifier => drop(parser.modifier(name, name)?),
            What::IntProvider => drop(parser.named_provider::<i32>(name, name)?),
            What::FloatProvider => drop(parser.named_provider::<f32>(name, name)?),
        }
    }
    let broken = parser.opening.broken();
    library.leave_out(&broken);
    Ok(())
}

/// Rejects a vanilla table that reaches itself. One of a pack is only named in the log, as
/// vanilla does: a roll stops at [`MAX_NESTING`].
fn check_cycles(
    tables: &[LootTable],
    index: &BTreeMap<Id, usize>,
    changed: &BTreeMap<Id, Option<Value>>,
) -> Result<(), LootError> {
    let mut done = vec![false; tables.len()];
    if changed.is_empty() {
        for at in 0..tables.len() {
            visit(tables, at, &mut Vec::new(), &mut done)?;
        }
        return Ok(());
    }
    for at in changed.keys().filter_map(|name| index.get(name)) {
        if let Err(why) = visit(tables, *at, &mut Vec::new(), &mut done) {
            tracing::warn!(
                exception.message = %why,
                "a loot table of a data pack stops where it nests too deep"
            );
        }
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
    if path.len() >= MAX_NESTING {
        return Err(LootError::invalid(&table.id, "the tables nest too deep"));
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
