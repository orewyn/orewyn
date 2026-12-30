//! The items, tags and recipes of `data/vanilla`, as the kernel wants them
//! ([ADR-0173](../../../docs/adr/ADR-0173-item-facts-and-recipes-from-the-data.md)).

#[cfg(test)]
mod anvil_recorded;
mod book;
mod brewing;
mod edits;
mod instruments;
mod items;
mod kinetic;
mod load;
mod modifiers;
mod paintings;
mod recipes;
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

use crate::instance::vanilla::{extracted, json};
use crate::model::item::{ContainerFormat, ItemData, Pick};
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
        let names = self.names(value)?.into_iter();
        Ok(names.map(str::to_owned).collect())
    }

    /// As [`Tags::expand`], without a copy of each name. The recipes ask this for every slot.
    fn names<'a>(&'a self, value: &'a Value) -> anyhow::Result<BTreeSet<&'a str>> {
        let mut out = BTreeSet::new();
        for entry in one_or_many(value) {
            let entry = entry.as_str().context("an entry of a set is no string")?;
            if entry.starts_with('#') {
                out.extend(self.members(entry)?.iter().map(String::as_str));
            } else {
                out.insert(entry);
            }
        }
        Ok(out)
    }
}

/// The values of a list, or `value` itself when it is no list.
fn one_or_many(value: &Value) -> Vec<&Value> {
    value
        .as_array()
        .map_or_else(|| vec![value], |a| a.iter().collect())
}

/// The items with vanilla's recipes and no data pack.
#[cfg(test)]
pub(crate) fn load_vanilla(
    data_dir: &Path,
    ids: &BTreeMap<String, i32>,
) -> anyhow::Result<Arc<ItemData>> {
    let content = Content::vanilla(&data_dir.join(VERSION_NAME))?;
    load(data_dir, ids, true, &Arc::new(content))
}

/// Reads the items and recipes. `ids` is the item registry; `vanilla` is whether
/// vanilla's recipes are read too.
///
/// # Errors
///
/// Fails if a report, tag or recipe is missing or has another shape.
pub(crate) fn load(
    data_dir: &Path,
    ids: &BTreeMap<String, i32>,
    vanilla: bool,
    content: &Arc<Content>,
) -> anyhow::Result<Arc<ItemData>> {
    let version = data_dir.join(VERSION_NAME);
    let tags = |registry: &'static str| Tags {
        all: &content.tags,
        registry,
    };
    let table = items::load(&version, ids, &tags("block"), &tags("item"))?;
    let format: Arc<dyn ContainerFormat> = Arc::new(VanillaContainers);
    let recipes = load::recipes(
        vanilla,
        &version,
        &table,
        content,
        &format,
        &edits::Changes::default(),
    )?;
    let edits = edits::Editor::new(vanilla, version.clone(), table.clone(), Arc::clone(content));
    let trades = trades::load(&version, &table, &content.tags, &*format)?;
    Ok(Arc::new(ItemData {
        edits: Some(edits),
        table,
        recipes,
        paintings: paintings::load(&version, &tags("painting_variant"), content)?,
        format: Some(format),
        picks: picks(&version)?,
        trades,
        instruments: instruments::load(&version)?,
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
