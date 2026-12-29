//! The secrets of the settings files in a plugin's folder.

use orewyn_shared::world::config::ConfigNode;

use super::{SECRET, protect_setting, secret_name, secrets};
use crate::model::FolderChange;

/// [`protect_setting`] for every string of a settings file.
pub(crate) fn protect_settings(tree: &ConfigNode) {
    tree.strings("", &mut protect_setting);
}

/// Hides protected secrets in the recording of an edit.
pub(super) fn hide(change: &mut FolderChange) {
    // Secrets of any TOML, JSON or YAML file, not only of the settings file.
    for (path, bytes) in &change.files {
        if let Some(tree) = bytes.as_deref().and_then(|b| tree_of(path, b)) {
            protect_settings(&tree);
        }
    }
    for (path, bytes) in &mut change.files {
        let Some(bytes) = bytes else { continue };
        if secret_file(path) {
            *bytes = SECRET.as_bytes().to_vec();
        } else if let Ok(text) = std::str::from_utf8(bytes) {
            *bytes = secrets(text).into_bytes();
            // A secret that is written with escapes is not found in the text.
            if tree_of(path, bytes).is_some_and(|tree| holds_secret(&tree)) {
                *bytes = SECRET.as_bytes().to_vec();
            }
        }
    }
    for value in change.values.iter_mut().flat_map(|v| v.values_mut()) {
        *value = secrets(value);
    }
}

fn tree_of(path: &str, bytes: &[u8]) -> Option<ConfigNode> {
    crate::config::plugin_tree(path, std::str::from_utf8(bytes).ok()?).ok()
}

/// Whether a string of the tree still holds a protected secret.
fn holds_secret(tree: &ConfigNode) -> bool {
    let mut found = false;
    tree.strings("", &mut |_, value| found |= secrets(value) != value);
    found
}

/// Whether a file's name says that the whole of it is a secret.
fn secret_file(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path);
    let (stem, extension) = name.rsplit_once('.').unwrap_or((name, ""));
    ["pem", "key", "p12", "pfx"].contains(&extension) || (extension != "toml" && secret_name(stem))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_keeps_no_secret_in_a_recording() {
        let file = |text: &str| Some(text.as_bytes().to_vec());
        let mut change = FolderChange {
            plugin: "acme:shop".to_owned(),
            files: [
                (
                    "db.toml".to_owned(),
                    file("[db]\npassword = \"hunter22\"\n"),
                ),
                ("token.txt".to_owned(), file("abcdef")),
                (
                    "api.json".to_owned(),
                    file("{\"api\": {\"token\": \"plain-token-1\"}}"),
                ),
                (
                    "escaped.json".to_owned(),
                    file("{\"password\": \"pass\\/word9\"}"),
                ),
                (
                    "folded.yml".to_owned(),
                    file("password: >-\n  correct\n  horse9\n"),
                ),
                ("tls/server.pem".to_owned(), file("PRIVATE")),
            ]
            .into(),
            values: None,
        };
        hide(&mut change);
        let text: String = change
            .files
            .values()
            .flatten()
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .collect();
        for secret in [
            "hunter22",
            "abcdef",
            "PRIVATE",
            "plain-token-1",
            "word9",
            "horse9",
        ] {
            assert!(!text.contains(secret), "{text}");
        }
    }
}
