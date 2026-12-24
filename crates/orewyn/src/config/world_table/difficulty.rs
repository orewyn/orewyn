//! The `difficulty` key of a world.

use crate::config::settings::ConfigError;
use crate::config::worlds::bad;

use super::DIFFICULTIES;

/// The difficulty that the key names; `None` for an empty one.
pub(super) fn check(id: &str, name: &str) -> Result<Option<String>, ConfigError> {
    match name {
        "" => Ok(None),
        name if DIFFICULTIES.contains(&name) => Ok(Some(name.to_owned())),
        name => Err(bad(format!(
            "`{id}` has `difficulty = \"{name}\"`; the difficulties are {}",
            DIFFICULTIES.join(", ")
        ))),
    }
}
