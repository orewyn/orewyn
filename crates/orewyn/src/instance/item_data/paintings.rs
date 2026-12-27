//! The painting variants that a placed painting can have: those of the tag
//! `painting_variant/placeable`, with their sizes.

use std::path::Path;
use std::sync::Arc;

use anyhow::Context as _;
use serde_json::Value;

use super::{Tags, json};
use crate::model::item::PaintingKind;

/// In name order, so that a random pick repeats in a replay.
pub(super) fn load(version: &Path, tags: &Tags<'_>) -> anyhow::Result<Vec<PaintingKind>> {
    let names = tags.expand(&Value::String("#minecraft:placeable".into()))?;
    let dir = version.join("data/minecraft/painting_variant");
    names
        .into_iter()
        .map(|name| {
            let short = name.split_once(':').map_or(name.as_str(), |n| n.1);
            let file = json(&dir.join(format!("{short}.json")))?;
            let side = |key: &str| {
                let value = file.get(key).and_then(Value::as_u64);
                let value = value.and_then(|v| u8::try_from(v).ok());
                value.with_context(|| format!("the painting {name} has no {key}"))
            };
            let (width, height) = (side("width")?, side("height")?);
            let name = Arc::from(name.as_str());
            Ok(PaintingKind {
                name,
                width,
                height,
            })
        })
        .collect()
}
