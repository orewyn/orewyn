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

/// In name order, so that a random pick repeats in a replay.
pub(super) fn load(
    version: &Path,
    tags: &Tags<'_>,
    content: &Content,
) -> anyhow::Result<Vec<PaintingKind>> {
    let placeable = tags.expand(&Value::String("#minecraft:placeable".into()))?;
    let dir = version.join("data/minecraft/painting_variant");
    let mut files = BTreeMap::new();
    for entry in std::fs::read_dir(&dir).with_context(|| dir.display().to_string())? {
        let path = entry?.path();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy();
        files.insert(format!("minecraft:{stem}"), json(&path)?);
    }
    files.extend(content.added_paintings.clone());
    files
        .into_iter()
        .map(|(name, file)| {
            let side = |key: &str| {
                let value = file.get(key).and_then(Value::as_u64);
                let value = value.and_then(|v| u8::try_from(v).ok());
                value.with_context(|| format!("the painting {name} has no {key}"))
            };
            let (width, height) = (side("width")?, side("height")?);
            let placeable = placeable.contains(&name);
            let name = Arc::from(name.as_str());
            Ok(PaintingKind {
                name,
                width,
                height,
                placeable,
            })
        })
        .collect()
}
