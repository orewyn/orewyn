//! The plugin folders of a test directory.

use std::path::Path;

use super::plugins::Dir;

/// Makes `datapacks/<name>` of the world `folder` a data pack.
pub fn pack_meta(folder: &Path, name: &str) {
    let file = folder.join("datapacks").join(name).join("pack.mcmeta");
    std::fs::create_dir_all(file.parent().expect("a file has a folder")).unwrap();
    let meta = r#"{"pack": {"description": "a", "min_format": 129, "max_format": 129}}"#;
    std::fs::write(file, meta).unwrap();
}

/// Gives the world `folder` vanilla's advancements as a data pack: Orewyn holds none, and a
/// plugin or a pack brings them.
pub fn vanilla_advancements(folder: &Path) {
    pack_meta(folder, "vanilla");
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1/data");
    copy(
        &data.join("minecraft/advancement"),
        &folder.join("datapacks/vanilla/data/minecraft/advancement"),
    );
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("the world folder can be written");
    let entries = std::fs::read_dir(from).expect("run `cargo xtask extract-data`");
    for entry in entries {
        let entry = entry.expect("a file of the extraction");
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), to).expect("the file is copied");
        }
    }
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
