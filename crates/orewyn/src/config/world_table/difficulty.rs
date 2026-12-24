//! The `difficulty` key of a world.

use crate::model::Difficulty;

use crate::config::settings::ConfigError;
use crate::config::worlds::bad;

/// The difficulty that the key names; `None` for an empty one.
pub(super) fn check(id: &str, name: &str) -> Result<Option<Difficulty>, ConfigError> {
    if name.is_empty() {
        return Ok(None);
    }
    Difficulty::parse(name).map(Some).ok_or_else(|| {
        bad(format!(
            "`{id}` has `difficulty = \"{name}\"`; the difficulties are {}",
            Difficulty::ALL.map(Difficulty::name).join(", ")
        ))
    })
}
