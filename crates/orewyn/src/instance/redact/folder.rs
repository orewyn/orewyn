//! The secrets of the settings files in a plugin's folder.

use orewyn_shared::world::config::ConfigNode;

use super::{protect_setting, secrets};
use crate::model::FolderChange;

/// [`protect_setting`] for every string of a settings file.
pub(crate) fn protect_settings(tree: &ConfigNode) {
    tree.strings("", &mut protect_setting);
}

/// Hides protected secrets in the recording of an edit.
pub(super) fn hide(change: &mut FolderChange) {
    for bytes in change.files.values_mut().flatten() {
        if let Ok(text) = std::str::from_utf8(bytes) {
            *bytes = secrets(text).into_bytes();
        }
    }
    for value in change.values.iter_mut().flat_map(|v| v.values_mut()) {
        *value = secrets(value);
    }
}
