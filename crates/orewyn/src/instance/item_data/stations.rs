//! What the grindstone and the loom take from the data.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use crate::model::item::{Ingredient, ItemTable, Recipes};
use crate::storage::anvil::crafting::{Grind, Loom};
use anyhow::Context as _;
use serde_json::Value;

use super::{Tags, json};

/// Reads both stations into `recipes`.
pub(super) fn load(
    version: &Path,
    items: &ItemTable,
    tags: &orewyn_datapack::Tags,
    recipes: &mut Recipes,
) -> anyhow::Result<()> {
    recipes.grinding = Some(Arc::new(grindstone(version, items)?));
    recipes.weaving = Some(Arc::new(loom(version, items, tags)?));
    Ok(())
}

fn grindstone(version: &Path, items: &ItemTable) -> anyhow::Result<Grind> {
    let dir = version.join("data/minecraft/enchantment");
    let mut costs = BTreeMap::new();
    let files = std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))?;
    for file in files {
        let path = file?.path();
        let cost = json(&path)?;
        let number = |key: &str| {
            let value = cost.get("min_cost").and_then(|c| c.get(key));
            let value = value
                .and_then(Value::as_i64)
                .and_then(|v| i32::try_from(v).ok());
            value.with_context(|| format!("{}: no min_cost.{key}", path.display()))
        };
        let name = path.file_stem().and_then(|n| n.to_str());
        let name = name.context("an enchantment file has no name")?;
        let entry = (number("base")?, number("per_level_above_first")?);
        costs.insert(format!("minecraft:{name}"), entry);
    }
    Ok(Grind {
        book: items.get("minecraft:book").map(Arc::clone),
        costs,
    })
}

fn loom(version: &Path, items: &ItemTable, all: &orewyn_datapack::Tags) -> anyhow::Result<Loom> {
    let tags = Tags {
        all,
        registry: "item",
    };
    let patterns = Tags {
        all,
        registry: "banner_pattern",
    };
    let ids = |tag: &str| -> anyhow::Result<Ingredient> {
        let names = tags.expand(&Value::from(tag))?;
        Ok(names
            .iter()
            .filter_map(|n| Some(items.get(n)?.id))
            .collect())
    };
    let mut by_item = BTreeMap::new();
    for name in tags.expand(&Value::from("#minecraft:loom_patterns"))? {
        let Some(item) = items.get(&name) else {
            continue;
        };
        let short = name.strip_prefix("minecraft:").unwrap_or(&name);
        let report = json(&version.join(format!("reports/items/{short}.json")))?;
        let provided = report
            .get("components")
            .and_then(|c| c.get("minecraft:provides_banner_patterns"))
            .and_then(Value::as_str);
        let tag = provided.and_then(|p| p.strip_prefix('#'));
        // A pack can put any item into the tag.
        let Some(members) = tag.and_then(|tag| ordered(&patterns, tag).ok()) else {
            tracing::warn!(
                minecraft.item.id = %name,
                "an item of `#loom_patterns` provides no tag of patterns"
            );
            continue;
        };
        by_item.insert(item.id, members);
    }
    Ok(Loom {
        banners: ids("#minecraft:banners")?,
        dyes: ids("#minecraft:loom_dyes")?,
        free: ordered(&patterns, "no_item_required")?,
        items: by_item,
    })
}

/// The entries of a tag of banner patterns in the order of its files, which is the order
/// that the client numbers them in.
fn ordered(patterns: &Tags<'_>, tag: &str) -> anyhow::Result<Vec<Arc<str>>> {
    let members = patterns.members(tag)?;
    Ok(members.iter().map(|m| Arc::from(m.as_str())).collect())
}
