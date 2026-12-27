//! The plugin folders of a test directory.

#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test setup fails loudly; each test file uses some helpers"
)]

use std::path::Path;

use super::plugins::Dir;

/// Makes `datapacks/<name>` of the world `folder` a data pack.
pub fn pack_meta(folder: &Path, name: &str) {
    let file = folder.join("datapacks").join(name).join("pack.mcmeta");
    std::fs::create_dir_all(file.parent().expect("a file has a folder")).unwrap();
    let meta = r#"{"pack": {"description": "a", "min_format": 129, "max_format": 129}}"#;
    std::fs::write(file, meta).unwrap();
}

impl Dir {
    /// Writes a file into the folder of a plugin, such as its `config.toml`.
    pub fn file(self, id: &str, path: &str, text: &str) -> Self {
        let id: orewyn::plugin::PluginId = id.parse().expect("test plugin ID is valid");
        let file = self.path.join(id.folder()).join(path);
        std::fs::create_dir_all(file.parent().expect("a file has a folder")).unwrap();
        std::fs::write(file, text).unwrap();
        self
    }

    /// Writes the `config.toml` of a plugin from the keys of an inline
    /// table, such as `alerts = true, max-speed = 0.7`.
    pub fn settings(self, id: &str, keys: &str) -> Self {
        let table: toml::Table =
            toml::from_str(&format!("s = {{ {keys} }}")).expect("test settings are valid TOML");
        let text = toml::to_string(&table["s"]).expect("a table writes as TOML");
        self.file(id, "config.toml", &text)
    }
}
