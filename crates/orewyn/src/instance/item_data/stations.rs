//! What the grindstone and the loom take from the data.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::model::item::{Ingredient, ItemTable, Recipes, StationFiles};
use crate::storage::anvil::crafting::{Grind, Loom};
use serde_json::Value;

use super::Tags;
use super::items::BannerPatterns;

pub(super) fn read(banner_patterns: BannerPatterns) -> StationFiles {
    StationFiles { banner_patterns }
}

/// Puts both stations into `recipes`.
pub(super) fn load(
    files: &StationFiles,
    items: &ItemTable,
    tags: &orewyn_datapack::Tags,
    recipes: &mut Recipes,
) -> anyhow::Result<()> {
    recipes.grinding = Some(Arc::new(Grind));
    recipes.weaving = Some(Arc::new(loom(files, items, tags)?));
    Ok(())
}

fn loom(
    files: &StationFiles,
    items: &ItemTable,
    all: &orewyn_datapack::Tags,
) -> anyhow::Result<Loom> {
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
        let provided = files.banner_patterns.get(&name);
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
