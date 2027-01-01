//! What the commands read from the vanilla data.

use std::collections::BTreeMap;
use std::path::Path;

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
        dialog: all.registry("dialog"),
        block: all.registry("block"),
        entity: all.registry("entity_type"),
        biome: all.registry("worldgen/biome"),
        poi: all.registry("point_of_interest_type"),
    }
}
