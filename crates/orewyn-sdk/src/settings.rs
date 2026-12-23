//! The plugin's own settings from the instance config,
//! `[plugins."<id>".settings]` (`host:settings/read`, which may run in
//! decide). Values are text; a list arrives with its items separated by
//! commas. A child ID also reads its parents' tables. A restart applies a
//! change.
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
        /// A setting as text, or `None` when the config does not set it.
        #[must_use]
        pub fn setting(&self, key: &str) -> Option<String> {
            read::get(key).ok()
        }

        /// A setting parsed as `T`, or `None` when it is not set or does not parse.
        #[must_use]
        pub fn setting_as<T: FromStr>(&self, key: &str) -> Option<T> {
            self.setting(key)?.parse().ok()
        }

        /// The keys that the config sets, in order.
        #[must_use]
        pub fn setting_keys(&self) -> Vec<String> {
            read::keys()
                .map(|k| k.lines().map(ToString::to_string).collect())
                .unwrap_or_default()
        }
    }
}
