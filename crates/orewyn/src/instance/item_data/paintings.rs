//! The painting variants of the vanilla data and of the data packs, with their sizes, and
//! which of them are in the tag `painting_variant/placeable`.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use orewyn_datapack::Content;
use serde_json::Value;

use super::{Tags, json};
use crate::model::item::PaintingKind;

/// The width and height of a painting variant.
fn size(name: &str, file: &Value) -> anyhow::Result<(u8, u8)> {
    let side = |key: &str| {
        let value = file.get(key).and_then(Value::as_u64);
        let value = value.and_then(|v| u8::try_from(v).ok());
        value.with_context(|| format!("the painting {name} has no {key}"))
    };
    Ok((side("width")?, side("height")?))
}

/// Reads the painting variants of vanilla.
pub(super) fn read(version: &Path) -> anyhow::Result<BTreeMap<String, (u8, u8)>> {
    let dir = version.join("data/minecraft/painting_variant");
    let mut found = BTreeMap::new();
    for entry in std::fs::read_dir(&dir).with_context(|| dir.display().to_string())? {
        let path = entry?.path();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        let name = format!("minecraft:{stem}");
        let size = size(&name, &json(&path)?)?;
        found.insert(name, size);
    }
    Ok(found)
}

/// The variants of vanilla and of the packs. In name order, so that a random pick repeats
/// in a replay.
pub(super) fn load(
    mut sizes: BTreeMap<String, (u8, u8)>,
    tags: &Tags<'_>,
    content: &Content,
) -> anyhow::Result<Vec<PaintingKind>> {
    let placeable = tags.expand(&Value::String("#minecraft:placeable".into()))?;
    for (name, file) in &content.added_paintings {
        sizes.insert(name.clone(), size(name, file)?);
    }
    Ok(sizes
        .into_iter()
        .map(|(name, (width, height))| PaintingKind {
            placeable: placeable.contains(&name),
            name: Arc::from(name.as_str()),
            width,
            height,
        })
        .collect())
}
