//! The plugin's own folder, `plugins/<namespace>.<name>/`
//! (`host:settings/read`, which may run in decide). `ctx.setting` reads its
//! `config.toml`: values are text, a list arrives with its items separated by
//! commas, and a child ID also reads its parents' values. `ctx.config_file`
//! reads any file of the folder. Put the default files in `[plugin.files]` of
//! the manifest. A restart applies a change.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn limit(ctx: &Ctx) -> f64 {
//!     ctx.setting_as::<f64>("max-speed").unwrap_or(0.7)
//! }
//! # let _ = limit;
//! ```

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::{String, ToString};
    use alloc::vec::Vec;
    use core::str::FromStr;

    use crate::ctx::Ctx;
    use crate::world::host::settings::read;

    impl Ctx {
        /// A setting as text, or `None` when `config.toml` does not set it.
        #[must_use]
        pub fn setting(&self, key: &str) -> Option<String> {
            read::get(key).ok()
        }

        /// A setting parsed as `T`, or `None` when it is not set or does not parse.
        #[must_use]
        pub fn setting_as<T: FromStr>(&self, key: &str) -> Option<T> {
            self.setting(key)?.parse().ok()
        }

        /// The keys that `config.toml` sets, in order.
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
    }
}
