//! The plugin's own folder, `plugins/<namespace>.<name>/`
//! (`host:settings/read`, which you can call in decide). `ctx.setting` reads its
//! `config.toml`, `config.json`, `config.yml` or `config.yaml`. Values are text, and a list arrives with its
//! items separated by commas. A child ID also reads its parents' values.
//! `ctx.config_file` reads any file of the folder. `ctx.config_tree` reads a TOML,
//! JSON or YAML file with its nested tables, lists and the line of each value.
//!
//! Put the default files in `[plugin.files]` of the manifest. With
//! `host:settings/write`, `ctx.add_setting` adds a key that an update of the
//! plugin brought, and keeps what the admin wrote. When a file changes, on disk or by a parent's folder,
//! `#[orewyn::settings_changed]` runs and every read gives the new values.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn limit(ctx: &Ctx) -> f64 {
//!     ctx.setting_as::<f64>("max-speed").unwrap_or(0.7)
//! }
//! # let _ = limit;
//! ```

use alloc::string::{String, ToString};
use alloc::vec::Vec;

pub use orewyn_shared::world::config::{ConfigNode, ConfigValue};

/// The name of the sender of a settings change among the host messages.
pub(crate) const SENDER: &str = "host:settings";

/// Files of the plugin's folder, or of a parent's, that changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsChanged {
    /// Their paths, such as `config.toml`.
    pub files: Vec<String>,
}

pub(crate) fn changed(bytes: &[u8]) -> SettingsChanged {
    SettingsChanged {
        files: core::str::from_utf8(bytes)
            .unwrap_or_default()
            .lines()
            .map(ToString::to_string)
            .collect(),
    }
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::{String, ToString};
    use alloc::vec::Vec;
    use core::str::FromStr;

    use super::ConfigNode;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::settings::{read, write};

    impl Ctx {
        /// A setting as text, or `None` when the settings file does not set it.
        #[must_use]
        pub fn setting(&self, key: &str) -> Option<String> {
            read::get(key).ok()
        }

        /// A setting parsed as `T`, or `None` when it is not set or does not parse.
        #[must_use]
        pub fn setting_as<T: FromStr>(&self, key: &str) -> Option<T> {
            self.setting(key)?.parse().ok()
        }

        /// The keys that the settings file sets, in order.
        #[must_use]
        pub fn setting_keys(&self) -> Vec<String> {
            read::keys()
                .map(|k| k.lines().map(ToString::to_string).collect())
                .unwrap_or_default()
        }

        /// The paths of the files in the plugin's folder, in order.
        #[must_use]
        pub fn config_files(&self) -> Vec<String> {
            read::files()
                .map(|f| f.lines().map(ToString::to_string).collect())
                .unwrap_or_default()
        }

        /// The bytes of a file in the plugin's folder, such as `kits/pvp.toml`.
        #[must_use]
        pub fn config_file(&self, path: &str) -> Option<Vec<u8>> {
            read::file(path).ok()
        }

        /// A TOML, JSON or YAML file of the folder, such as `config.toml` or
        /// `kits/pvp.json`, with its tables and lists and the line of each
        /// value. A `null` of JSON or YAML is not set.
        ///
        /// ```ignore
        /// let kits = ctx.config_tree("config.toml")?;
        /// for (name, kit) in kits.get("kits").map_or(&[][..], ConfigNode::entries) {
        ///     let items = kit.get("items").map_or(&[][..], ConfigNode::items);
        /// }
        /// ```
        ///
        /// # Errors
        ///
        /// When there is no such file, it does not parse or the permission is
        /// missing.
        pub fn config_tree(&self, path: &str) -> Result<ConfigNode, Error> {
            let bytes = read::tree(path)?;
            orewyn_shared::world::db::decode(&bytes)
                .ok_or_else(|| Error::new("the settings tree is not valid"))
        }

        /// Adds `value` at the dotted `key` of a file of the folder when nothing is there,
        /// under `comment`. The file is TOML, JSON or YAML, and JSON keeps no comment. The
        /// value is written as TOML for each format: `"8"` is a number, and `"\"8\""` is a
        /// string. The rest of the file stays. Gives `false` when the key is set.
        ///
        /// A call that
        /// names a settings file, such as `config.toml`, goes to the one that the admin has.
        /// Needs `host:settings/write`.
        ///
        /// Every copy reads the key from the next tick, when
        /// `#[orewyn::settings_changed]` runs. Thus no copy sees a folder
        /// change in the middle of a tick.
        ///
        /// # Errors
        ///
        /// When the file or the value does not parse, or a part of the key is not a table.
        /// The same when the key needs a change to the file. That is a YAML table written as
        /// `{...}`, or a `null` on the way to the key. Also when the folder is full or the
        /// permission is missing.
        pub fn add_setting(
            &mut self,
            path: &str,
            key: &str,
            value: &str,
            comment: &str,
        ) -> Result<bool, Error> {
            Ok(write::add(path, key, value, comment)?)
        }
    }
}
