//! What the harness reads from the vanilla reports, to name what players see.

use crate::tools::harness::describe::ItemNames;

/// A report of the first version under `data-dir`.
fn report(data_dir: &std::path::Path, name: &str) -> Result<String, String> {
    let missing = || {
        format!(
            "{} has no `reports/{name}`; run `cargo xtask extract-data`",
            data_dir.display()
        )
    };
    let mut versions: Vec<_> = std::fs::read_dir(data_dir)
        .map_err(|_| missing())?
        .flatten()
        .map(|e| e.path().join("reports").join(name))
        .filter(|p| p.exists())
        .collect();
    versions.sort();
    let path = versions.first().ok_or_else(missing)?;
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The block states, to name what a player observes.
pub(crate) fn read_blocks(
    data_dir: &std::path::Path,
) -> Result<orewyn_shared::world::BlockRegistry, String> {
    orewyn_shared::world::BlockRegistry::from_report(&report(data_dir, "blocks.json")?)
        .map_err(|e| e.to_string())
}

/// The item names, to name what a menu shows.
pub(crate) fn read_items(data_dir: &std::path::Path) -> Result<ItemNames, String> {
    read_registry(data_dir, "minecraft:item")
}

/// The entity type names, to name what a watching player sees.
pub(crate) fn read_entity_kinds(data_dir: &std::path::Path) -> Result<ItemNames, String> {
    read_registry(data_dir, "minecraft:entity_type")
}

/// The names of the entries of one registry by their ID, without `minecraft:`.
fn read_registry(data_dir: &std::path::Path, registry: &str) -> Result<ItemNames, String> {
    let doc: serde_json::Value =
        serde_json::from_str(&report(data_dir, "registries.json")?).map_err(|e| e.to_string())?;
    let entries = doc[registry]["entries"]
        .as_object()
        .ok_or_else(|| format!("the registry report has no {registry}"))?;
    Ok(entries
        .iter()
        .filter_map(|(name, e)| {
            let id = i32::try_from(e["protocol_id"].as_i64()?).ok()?;
            Some((id, name.trim_start_matches("minecraft:").to_owned()))
        })
        .collect())
}
