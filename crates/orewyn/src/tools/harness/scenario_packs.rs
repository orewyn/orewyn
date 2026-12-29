//! The data pack that a scenario gives its default world.

use std::path::{Component, Path};

use crate::tools::harness::scenario_api::Scenario;

/// The `pack.mcmeta` of the pack.
const META: &str = r#"{"pack":{"description":"the data pack of the scenario"}}"#;

impl Scenario {
    /// Puts a file into the data pack of the default world (the first of
    /// [`Scenario::worlds`]), such as `data/minecraft/tags/item/planks.json`. The pack holds for
    /// the whole instance from its start. The default world is then saved in a temporary folder,
    /// so the instance also keeps its players, as with [`Scenario::keep_players`].
    #[must_use]
    pub fn data_pack(mut self, path: &str, contents: impl Into<Vec<u8>>) -> Self {
        self.plan.data_pack.push((path.to_owned(), contents.into()));
        self
    }
}

/// Writes the pack `datapacks/scenario` into the world folder `world`.
///
/// # Errors
///
/// A path that leaves the pack, or a file that cannot be written.
pub fn write(world: &Path, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    if files.is_empty() {
        return Ok(());
    }
    let pack = world.join("datapacks/scenario");
    let meta = ("pack.mcmeta", META.as_bytes());
    let given = files.iter().map(|(path, bytes)| (path.as_str(), &**bytes));
    for (path, bytes) in std::iter::once(meta).chain(given) {
        let inside = Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_)));
        if !inside {
            return Err(format!("data_pack: `{path}` is no path inside a pack"));
        }
        let file = pack.join(path);
        let folder = file.parent().unwrap_or(&pack);
        std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        std::fs::write(&file, bytes).map_err(|e| format!("data_pack: `{path}`: {e}"))?;
    }
    Ok(())
}
