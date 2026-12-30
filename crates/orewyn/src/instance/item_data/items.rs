//! The facts of each item, from the item reports. Sets that name a tag are read as they are
//! written, and [`resolve`] resolves them.

use std::collections::BTreeMap;
use std::path::Path;

use crate::model::item::{ItemKind, ItemTable};
use anyhow::Context as _;
use serde_json::Value;

use super::songs::Songs;
use super::{Tags, json, owned, report};

/// The tag of banner patterns that an item provides, by item.
pub(super) type BannerPatterns = BTreeMap<String, String>;

/// Reads the report of each item of `ids`.
pub(super) fn read(
    version: &Path,
    ids: &BTreeMap<String, i32>,
) -> anyhow::Result<(Vec<ItemKind>, BannerPatterns)> {
    let songs = Songs::load(version)?;
    let mut items = Vec::with_capacity(ids.len());
    let mut banner_patterns = BannerPatterns::new();
    for (name, id) in ids {
        let short = name.split_once(':').map_or(name.as_str(), |n| n.1);
        let report = json(&version.join(format!("reports/items/{short}.json")))?;
        let c = report
            .get("components")
            .with_context(|| format!("{name} has no components"))?;
        let provided = c.get("minecraft:provides_banner_patterns");
        if let Some(provided) = provided.and_then(Value::as_str) {
            banner_patterns.insert(name.clone(), provided.to_owned());
        }
        items.push(report::item(name, *id, c, &songs).with_context(|| name.clone())?);
    }
    Ok((items, banner_patterns))
}

/// The table of the items, with the tags that the written sets name.
pub(super) fn resolve(
    mut items: Vec<ItemKind>,
    blocks: &Tags<'_>,
    item_tags: &Tags<'_>,
) -> anyhow::Result<ItemTable> {
    for item in &mut items {
        let name = &item.name;
        for rule in item.tool.iter_mut().flat_map(|tool| &mut tool.rules) {
            let set = blocks.resolve(rule.blocks.iter().map(String::as_str));
            rule.blocks = owned(set.with_context(|| name.clone())?);
        }
        let set = item_tags.resolve(item.repairable.iter().map(String::as_str));
        item.repairable = owned(set.with_context(|| name.clone())?)
            .into_iter()
            .collect();
    }
    Ok(ItemTable::new(items))
}
