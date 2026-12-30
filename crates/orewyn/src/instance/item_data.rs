//! The items, tags and recipes of `data/vanilla`, as the kernel wants them
//! ([ADR-0173](../../../docs/adr/ADR-0173-item-facts-and-recipes-from-the-data.md)).

mod book;
mod brewing;
mod edits;
mod files;
mod instruments;
mod items;
mod kinetic;
mod load;
mod modifiers;
mod paintings;
mod recipes;
mod report;
mod smithing;
mod songs;
mod special;
mod stations;
#[cfg(test)]
mod tests;
mod trades;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use crate::instance::prepared;
use crate::instance::vanilla::{extracted, json};
use crate::model::item::{ContainerFormat, ItemData, ItemFiles, Pick};
use crate::storage::anvil::VanillaContainers;
use crate::version::VERSION_NAME;
use anyhow::Context as _;
use orewyn_datapack::Content;
use serde::Deserialize;
use serde_json::Value;

/// The tags of one registry.
struct Tags<'a> {
    all: &'a orewyn_datapack::Tags,
    registry: &'static str,
}

impl Tags<'_> {
    /// The names of a tag, in the order of its files.
    fn members(&self, tag: &str) -> anyhow::Result<&[String]> {
        let members = self.all.members(self.registry, tag);
        members.with_context(|| format!("there is no {} tag {tag}", self.registry))
    }

    /// The names that an ID, a `#tag` or a list of those means.
    fn expand(&self, value: &Value) -> anyhow::Result<BTreeSet<String>> {
        Ok(owned(self.names(value)?))
    }

    /// As [`Tags::expand`], without a copy of each name. The recipes ask this for every slot.
    fn names<'a>(&'a self, value: &'a Value) -> anyhow::Result<BTreeSet<&'a str>> {
        let entries = one_or_many(value).into_iter().map(entry);
        self.resolve(entries.collect::<anyhow::Result<Vec<_>>>()?)
    }

    /// The names that IDs and `#tags` mean.
    fn resolve<'a>(
        &'a self,
        entries: impl IntoIterator<Item = &'a str>,
    ) -> anyhow::Result<BTreeSet<&'a str>> {
        let mut out = BTreeSet::new();
        for entry in entries {
            if entry.starts_with('#') {
                out.extend(self.members(entry)?.iter().map(String::as_str));
            } else {
                out.insert(entry);
            }
        }
        Ok(out)
    }
}

/// One ID or `#tag` of a set.
fn entry(value: &Value) -> anyhow::Result<&str> {
    value.as_str().context("an entry of a set is no string")
}

/// The IDs and `#tags` of a set, as they are written.
fn written(value: &Value) -> anyhow::Result<BTreeSet<String>> {
    let entries = one_or_many(value).into_iter().map(entry);
    entries.map(|e| e.map(str::to_owned)).collect()
}

fn owned(names: BTreeSet<&str>) -> BTreeSet<String> {
    names.into_iter().map(str::to_owned).collect()
}

/// The values of a list, or `value` itself when it is no list.
fn one_or_many(value: &Value) -> Vec<&Value> {
    value
        .as_array()
        .map_or_else(|| vec![value], |a| a.iter().collect())
}

/// Vanilla's data with each recipe given as a pack gives it, so that the readers are tried on
/// every recipe of vanilla.
#[cfg(test)]
pub(crate) fn vanilla_content(data_dir: &Path) -> anyhow::Result<Content> {
    let mut content = Content::vanilla(&data_dir.join(VERSION_NAME))?;
    for recipe in content.recipes.values_mut() {
        recipe.pack = true;
    }
    Ok(content)
}

/// The items with [`vanilla_content`].
#[cfg(test)]
pub(crate) fn load_vanilla(
    data_dir: &Path,
    ids: &BTreeMap<String, i32>,
) -> anyhow::Result<Arc<ItemData>> {
    load(data_dir, ids, &Arc::new(vanilla_content(data_dir)?))
}

/// Reads the items and the recipes of the packs. `ids` is the item registry.
///
/// # Errors
///
/// Fails if a report, tag or recipe is missing or has another shape.
pub(crate) fn load(
    data_dir: &Path,
    ids: &BTreeMap<String, i32>,
    content: &Arc<Content>,
) -> anyhow::Result<Arc<ItemData>> {
    let version = data_dir.join(VERSION_NAME);
    let files = prepared::keep(data_dir, &prepared::ITEMS, || files::read(&version, ids))?;
    build(files, &version, content)
}

/// Applies the tags and packs of `content` to the vanilla `files`.
fn build(
    files: ItemFiles,
    version: &Path,
    content: &Arc<Content>,
) -> anyhow::Result<Arc<ItemData>> {
    let tags = |registry: &'static str| Tags {
        all: &content.tags,
        registry,
    };
    let table = items::resolve(files.items, &tags("block"), &tags("item"))?;
    let format: Arc<dyn ContainerFormat> = Arc::new(VanillaContainers);
    let stations = files.stations;
    let recipes = load::recipes(
        &stations,
        &table,
        content,
        &format,
        &edits::Changes::default(),
    )?;
    let edits = edits::Editor::new(stations, table.clone(), Arc::clone(content));
    let trades = trades::load(&files.trades, &table, &content.tags, &*format)?;
    Ok(Arc::new(ItemData {
        edits: Some(edits),
        table,
        recipes,
        paintings: paintings::load(files.paintings, &tags("painting_variant"), content)?,
        format: Some(format),
        picks: picks(version)?,
        trades,
        instruments: files.instruments,
    }))
}

/// What `picks` reads of the behaviour report: every other key is skipped, not kept
/// ([ADR-0186](../../../docs/adr/ADR-0186-tables-are-shared-and-chunks-are-packed.md)).
#[derive(Deserialize)]
struct PickReport {
    picks: Option<BTreeMap<String, Vec<String>>>,
}

/// The `picks` of the behaviour report: `"block": [item, property...]`.
fn picks(version: &Path) -> anyhow::Result<BTreeMap<String, Pick>> {
    let path = version.join("reports/behaviour.json");
    let report: PickReport =
        serde_json::from_str(&extracted(&path)?).with_context(|| path.display().to_string())?;
    let rows = report.picks.with_context(|| {
        format!(
            "{} has no `picks`: run `cargo xtask extract-data`",
            path.display()
        )
    })?;
    rows.into_iter()
        .map(|(block, row)| {
            let mut names = row.into_iter();
            let item = names.next().context("a pick has no item")?;
            let keeps = names
                .map(|n| {
                    n.split_once('=')
                        .map(|(property, value)| (property.into(), value.into()))
                })
                .collect::<Option<_>>();
            let keeps = keeps.context("a property has no value")?;
            Ok((block, Pick { item, keeps }))
        })
        .collect()
}
