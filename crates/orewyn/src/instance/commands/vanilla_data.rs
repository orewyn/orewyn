//! What the commands read from the vanilla data.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The members of each tag of a registry, such as `block`.
fn tags(all: &orewyn_datapack::Tags, registry: &str) -> BTreeMap<String, BTreeSet<String>> {
    all.of(registry)
        .map(|(tag, members)| (tag.to_owned(), members.iter().cloned().collect()))
        .collect()
}

/// The members of each tag of a registry in the order of the files.
fn ordered_tags(all: &orewyn_datapack::Tags, registry: &str) -> BTreeMap<String, Vec<String>> {
    all.of(registry)
        .map(|(tag, members)| (tag.to_owned(), members.to_vec()))
        .collect()
}

/// The block entity type of each block that has one, empty without the vanilla data.
pub(crate) fn block_entities(data_dir: &Path) -> BTreeMap<String, String> {
    let dir = data_dir.join(crate::version::VERSION_NAME);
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

/// The tags that commands read.
pub(crate) fn command_tags(all: &orewyn_datapack::Tags) -> crate::kernel::CommandTags {
    crate::kernel::CommandTags {
        dialog: ordered_tags(all, "dialog"),
        block: tags(all, "block"),
        entity: tags(all, "entity_type"),
        biome: tags(all, "worldgen/biome"),
        poi: tags(all, "point_of_interest_type"),
    }
}
