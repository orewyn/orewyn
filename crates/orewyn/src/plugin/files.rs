//! The files of a plugin's folder
//! ([ADR-0219](../../../docs/adr/ADR-0219-a-folder-for-each-plugin.md)).

use crate::plugin::id::PluginId;

/// What a path in a plugin's folder may look like, for messages.
pub const FILE_PATH_RULE: &str = "up to 4 parts joined by `/`, of letters, digits, `.`, `_` and `-`, \
     each not starting with `.`, 128 bytes in all";

/// Whether `path` names a file inside a plugin's folder. It cannot leave the
/// folder, and it is the same file on every operating system.
#[must_use]
pub fn valid_file_path(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    path.len() <= 128
        && parts.len() <= 4
        && parts.iter().all(|part| {
            !part.is_empty()
                && !part.starts_with('.')
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
}

impl PluginId {
    /// The name of the plugin's folder in the plugin directory:
    /// `acme.guard.fly` for `acme:guard/fly`. An ID holds no `.`, so no two
    /// IDs share a folder.
    #[must_use]
    pub fn folder(&self) -> String {
        self.as_str().replace([':', '/'], ".")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_stays_in_the_folder() {
        for good in ["config.toml", "kits/pvp.toml", "A-1_b.schem"] {
            assert!(valid_file_path(good), "{good}");
        }
        for bad in [
            "",
            "/etc/x",
            "../x",
            "a/../x",
            ".hidden",
            "a//b",
            "a\\b",
            "c:x",
            "a/b/c/d/e",
        ] {
            assert!(!valid_file_path(bad), "{bad}");
        }
    }

    #[test]
    fn each_id_has_its_own_folder() {
        let id: PluginId = "acme:guard/fly".parse().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(id.folder(), "acme.guard.fly");
    }
}
