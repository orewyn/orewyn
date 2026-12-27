//! What the reports and the data say about fire.

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::Value;

use super::json_files;

/// The odds of each block that fire can catch.
pub(super) fn flammable(doc: &Value) -> Option<BTreeMap<String, (u32, u32)>> {
    let odds = |v: &Value| u32::try_from(v.as_u64().unwrap_or(0)).unwrap_or(0);
    let rows = doc["flammable"].as_object()?;
    Some(
        rows.iter()
            .map(|(name, v)| (name.clone(), (odds(&v[0]), odds(&v[1]))))
            .collect(),
    )
}

/// The `infiniburn` tag of each vanilla dimension type, without its namespace.
pub(super) fn infiniburn(vanilla_dir: &Path) -> BTreeMap<String, String> {
    json_files(&vanilla_dir.join("data/minecraft/dimension_type"))
        .filter_map(|(id, doc)| {
            let tag = doc["infiniburn"].as_str()?.strip_prefix("#minecraft:")?;
            Some((id, tag.to_owned()))
        })
        .collect()
}
