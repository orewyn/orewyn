//! A key of a world that names one of a few values.

use crate::config::settings::ConfigError;
use crate::config::worlds::bad;

/// The value that `key` names, one of `all`, which `plural` calls them; `None` for an empty one.
pub(super) fn check(
    id: &str,
    (key, plural, all): (&str, &str, &[&str]),
    name: &str,
) -> Result<Option<String>, ConfigError> {
    match name {
        "" => Ok(None),
        name if all.contains(&name) => Ok(Some(name.to_owned())),
        name => Err(bad(format!(
            "`{id}` has `{key} = \"{name}\"`; the {plural} are {}",
            all.join(", ")
        ))),
    }
}
