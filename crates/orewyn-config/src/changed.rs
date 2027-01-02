//! Which keys differ between two texts of the config file, by name only: a value
//! may be a secret.

use std::collections::{BTreeMap, BTreeSet};

use toml::{Table, Value};

use crate::config::settings::ConfigError;
use crate::config::upgrade;

/// The keys whose value differs between `old` and `new`, with the defaults filled in, so that
/// a key that is written at its default is no change. A key is written as `log.level` and
/// `worlds."orewyn:world".difficulty`.
///
/// # Errors
///
/// One of the texts is not a config file.
pub fn changed_keys(old: &str, new: &str) -> Result<BTreeSet<String>, ConfigError> {
    let (old, new) = (keys(old)?, keys(new)?);
    let names = old.keys().chain(new.keys());
    Ok(names
        .filter(|name| old.get(*name) != new.get(*name))
        .cloned()
        .collect())
}

fn keys(text: &str) -> Result<BTreeMap<String, Value>, ConfigError> {
    let file = upgrade::read(text)?;
    let table = Table::try_from(file).map_err(|e| ConfigError::Value {
        key: "config-version",
        reason: e.to_string(),
    })?;
    let mut out = BTreeMap::new();
    flatten("", table, &mut out);
    Ok(out)
}

fn flatten(above: &str, table: Table, out: &mut BTreeMap<String, Value>) {
    for (name, value) in table {
        let bare = name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        let name = match (above, bare) {
            ("", true) => name,
            ("", false) => format!("\"{name}\""),
            (_, true) => format!("{above}.{name}"),
            (_, false) => format!("{above}.\"{name}\""),
        };
        match value {
            Value::Table(table) => flatten(&name, table, out),
            value => {
                out.insert(name, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_is_named_and_a_written_default_is_none() {
        let old = "motd = \"a\"\n[worlds.\"orewyn:world\"]\n";
        let new = "motd = \"b\"\nport = 25565\nonline-mode = false\n\
                   [worlds.\"orewyn:world\"]\ndifficulty = \"hard\"\n";
        let changed = changed_keys(old, new).unwrap();
        let expected = ["motd", "online-mode", "worlds.\"orewyn:world\".difficulty"];
        assert_eq!(changed.into_iter().collect::<Vec<_>>(), expected);
    }

    #[test]
    fn a_file_that_is_no_config_is_an_error() {
        assert!(changed_keys("", "motd = 1").is_err());
    }
}
