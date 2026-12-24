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
    // Secrets of any TOML file, not only of `config.toml`.
    for bytes in change.files.values().flatten() {
        let text = std::str::from_utf8(bytes).ok();
        if let Some(tree) = text.and_then(|t| crate::config::plugin_tree(t).ok()) {
            protect_settings(&tree);
        }
    }
    for (path, bytes) in &mut change.files {
        let Some(bytes) = bytes else { continue };
        if secret_file(path) {
            *bytes = SECRET.as_bytes().to_vec();
        } else if let Ok(text) = std::str::from_utf8(bytes) {
            *bytes = secrets(text).into_bytes();
        }
    }
    for value in change.values.iter_mut().flat_map(|v| v.values_mut()) {
        *value = secrets(value);
    }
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
        for secret in ["hunter22", "abcdef", "PRIVATE"] {
            assert!(!text.contains(secret), "{text}");
        }
    }
}
