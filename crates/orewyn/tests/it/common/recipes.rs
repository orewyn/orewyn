//! Vanilla's recipes for a world, as a data pack: the instance loads none by itself.

use std::path::Path;

use tempfile::TempDir;

use super::folders::pack_meta;

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).expect("run `cargo xtask extract-data`") {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), to).unwrap();
        }
    }
}

/// Puts every recipe of vanilla into a data pack of the world in `folder`.
pub fn pack(folder: &Path) {
    pack_meta(folder, "vanilla-recipes");
    let data = "data/minecraft/recipe";
    let to = folder.join("datapacks/vanilla-recipes").join(data);
    copy(&super::vanilla::dir().join(data), &to);
}

/// `config`, which ends in a world table that has no storage, with that world kept in a new
/// folder that has the pack. Keep the folder while the instance runs.
pub fn given(config: &str) -> (TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    pack(&folder);
    let config = format!(
        "{config}storage = \"vanilla:anvil\"\npath = {:?}\n",
        folder.display()
    );
    (dir, config)
}
