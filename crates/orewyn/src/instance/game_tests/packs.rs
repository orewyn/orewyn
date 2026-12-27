//! What a jigsaw block reads of the data packs: template pools, processor lists and
//! structures, with the structures that structure blocks saved.

use orewyn_shared::world::behaviour::DataPacks;

use super::{Folder, entry};
use crate::storage::anvil::{structure_file_json, structure_json};

/// The longest JSON file of a pool or a processor list that is read.
const MAX_WORLDGEN_JSON: u64 = 1024 * 1024;

/// `ponytail:` each lookup opens the zips again, and nothing is kept between presses. Upgrade
/// path: data packs as a whole.
impl Folder {
    /// An error for a file that a filter hides, so that the vanilla one is not taken.
    fn filtered(&self, id: &str, kind: &str, extension: &str) -> Option<Result<String, String>> {
        let hidden = self.packs.hides(&entry(id, kind, extension)?);
        hidden.then(|| Err("a data pack filters it out".to_owned()))
    }
}

impl DataPacks for Folder {
    fn read(&self, kind: &str, id: &str) -> Option<Result<String, String>> {
        if kind != "structure" {
            let Some(found) = self.packed(id, kind, "json", MAX_WORLDGEN_JSON) else {
                return self.filtered(id, kind, "json");
            };
            let text = found.and_then(|b| String::from_utf8(b).map_err(std::io::Error::other));
            return Some(text.map_err(|e| e.to_string()));
        }
        if let Some(kept) = self.kept().get(id) {
            return Some(Ok(structure_json(kept, self.data_version)));
        }
        let Some((path, found)) = self.structure_file(id) else {
            return self.filtered(id, kind, "nbt");
        };
        Some(
            found
                .map_err(|e| e.to_string())
                .and_then(|b| structure_file_json(&b, &path).map_err(|e| e.to_string())),
        )
    }
}
