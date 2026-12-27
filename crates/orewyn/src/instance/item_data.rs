//! The items, tags and recipes of `data/vanilla`, as the kernel wants them
//! ([ADR-0173](../../../docs/adr/ADR-0173-item-facts-and-recipes-from-the-data.md)).

#[cfg(test)]
mod anvil_recorded;
mod book;
mod brewing;
mod edits;
mod instruments;
mod items;
mod load;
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
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::model::item::{ContainerFormat, ItemData, Pick};
use crate::storage::anvil::VanillaContainers;
use crate::version::VERSION_NAME;
use anyhow::Context as _;
use serde_json::Value;

fn json(path: &Path) -> anyhow::Result<Value> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", path.display()))?;
    serde_json::from_str(&text).with_context(|| path.display().to_string())
}

/// The tags of one registry, expanded on demand.
struct Tags {
    dir: PathBuf,
}

impl Tags {
    fn add(&self, entry: &str, out: &mut BTreeSet<String>, depth: u8) -> anyhow::Result<()> {
        let Some(tag) = entry.strip_prefix('#') else {
            out.insert(entry.to_owned());
            return Ok(());
        };
        anyhow::ensure!(depth < 16, "the tag {entry} includes itself");
        let name = tag.split_once(':').map_or(tag, |t| t.1);
        let file = json(&self.dir.join(format!("{name}.json")))?;
        let values = file.get("values").and_then(Value::as_array);
        for value in values.context("a tag has no values")? {
            let id = value.as_str().or_else(|| value.get("id")?.as_str());
            self.add(id.context("a tag entry has no ID")?, out, depth + 1)?;
        }
        Ok(())
    }

    /// The names that an ID, a `#tag` or a list of those means.
    fn expand(&self, value: &Value) -> anyhow::Result<BTreeSet<String>> {
        let mut out = BTreeSet::new();
        let entries = value
            .as_array()
            .map_or_else(|| vec![value], |a| a.iter().collect());
        for entry in entries {
            let entry = entry.as_str().context("an entry of a set is no string")?;
            self.add(entry, &mut out, 0)?;
        }
        Ok(out)
    }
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
) -> anyhow::Result<Arc<ItemData>> {
    let version = data_dir.join(VERSION_NAME);
    let tags = |registry: &str| Tags {
        dir: version.join("data/minecraft/tags").join(registry),
    };
    let table = items::load(&version, ids, &tags("block"), &tags("item"))?;
    let format: Arc<dyn ContainerFormat> = Arc::new(VanillaContainers);
    let recipes = load::recipes(
        vanilla,
        &version,
        &table,
        &tags("item"),
        &format,
        &edits::Changes::default(),
    )?;
    let edits = edits::Editor::new(vanilla, version.clone(), table.clone());
    let trades = trades::load(&version, &table, &*format)?;
    Ok(Arc::new(ItemData {
        edits: Some(edits),
        table,
        recipes,
        paintings: paintings::load(&version, &tags("painting_variant"))?,
        format: Some(format),
        picks: picks(&version)?,
        trades,
        instruments: instruments::load(&version)?,
    }))
}

/// The `picks` of the behaviour report: `"block": [item, property...]`.
fn picks(version: &Path) -> anyhow::Result<BTreeMap<String, Pick>> {
    let path = version.join("reports/behaviour.json");
    let report = json(&path)?;
    let rows = report.get("picks").and_then(Value::as_object);
    let rows = rows.with_context(|| {
        format!(
            "{} has no `picks`: run `cargo xtask extract-data`",
            path.display()
        )
    })?;
    rows.iter()
        .map(|(block, row)| {
            let row = row.as_array().context("a pick is no list")?;
            let mut names = row.iter().map(|n| n.as_str().map(str::to_owned));
            let item = names.next().flatten().context("a pick has no item")?;
            let keeps = names
                .map(|n| {
                    let (property, value) =
                        n?.split_once('=').map(|(p, v)| (p.into(), v.into()))?;
                    Some((property, value))
                })
                .collect::<Option<_>>();
            let keeps = keeps.context("a property has no value")?;
            Ok((block.clone(), Pick { item, keeps }))
        })
        .collect()
}
