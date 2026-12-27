//! A config key that names a plugin.

use crate::config::settings::ConfigError;
use crate::config::worlds::valid_world_id;

pub(crate) fn plugin_id(
    table: &'static str,
    id: &str,
    key: &str,
    value: &str,
) -> Result<Option<String>, ConfigError> {
    if value.is_empty() {
        return Ok(None);
    }
    if valid_world_id(value) {
        Ok(Some(value.to_owned()))
    } else {
        Err(ConfigError::Value {
            key: table,
            reason: format!(
                "`{id}` has `{key} = \"{value}\"`, which is not a plugin ID (`vendor:name`)"
            ),
        })
    }
}
