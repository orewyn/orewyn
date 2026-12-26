//! What the commands read from the vanilla data.

use std::collections::{BTreeMap, BTreeSet};

use crate::config::Config;
use crate::vanilla::worldgen::features::Tags;

/// The members of each tag of a registry, such as `block`; empty without the vanilla data.
pub(super) fn tags(config: &Config, registry: &str) -> BTreeMap<String, BTreeSet<String>> {
    let dir = config.data_dir.join(crate::version::VERSION_NAME);
    Tags::load(&dir, registry)
        .all()
        .map(|(tag, members)| (format!("minecraft:{tag}"), members.clone()))
        .collect()
}

/// The block entity type of each block that has one, empty without the vanilla data.
pub(super) fn block_entities(config: &Config) -> BTreeMap<String, String> {
    let dir = config.data_dir.join(crate::version::VERSION_NAME);
    let report = std::fs::read_to_string(dir.join("reports/block_entities.json"));
    let report = report
        .ok()
        .and_then(|text| serde_json::from_str::<BTreeMap<String, serde_json::Value>>(&text).ok());
    let kind = |(block, entry): (String, serde_json::Value)| {
        let id = entry.get("compound")?.get("id")?.get("string")?;
        Some((block, id.as_str()?.to_owned()))
    };
    report.into_iter().flatten().filter_map(kind).collect()
}
