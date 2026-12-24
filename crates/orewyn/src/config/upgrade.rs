//! The version of the config schema, and the upgrade of an older file
//! ([ADR i0299](../../../../docs/adr/i0299-version-the-config-schema.md)).

use toml::{Table, Value};

use crate::config::settings::value;
use crate::config::{ConfigError, ConfigFile};

/// The schema that this build reads. Raise it when a key is renamed, removed or
/// changes its meaning or default, and add the step from the version before.
pub const CONFIG_VERSION: u32 = 1;

const KEY: &str = "config-version";

/// `STEPS[n]` turns a file of version `n` into one of version `n + 1`; the
/// array length makes a new version without its step a compile error.
const STEPS: [fn(&mut Table); CONFIG_VERSION as usize] = [unversioned];

/// Version 0 is a file without the version key. Every key added since was
/// optional, so nothing changes.
fn unversioned(_: &mut Table) {}

/// Parses the text of a config file of any version up to this one. Also returns
/// the version of the file when it is older.
pub(super) fn read(text: &str) -> Result<(ConfigFile, Option<u32>), ConfigError> {
    let mut table: Table = toml::from_str(text)?;
    let version = version(table.get(KEY))?;
    let written = table.clone();
    for step in STEPS.iter().skip(version as usize) {
        step(&mut table);
    }
    // The text, when no step changed anything, so that errors name their line.
    let file = if table == written {
        toml::from_str(text)?
    } else {
        table.try_into()?
    };
    Ok((file, (version < CONFIG_VERSION).then_some(version)))
}

/// Checked before the keys, so that a newer file is named as such and not by
/// the first key that this build does not know.
fn version(written: Option<&Value>) -> Result<u32, ConfigError> {
    let Some(written) = written else {
        return Ok(0);
    };
    written
        .as_integer()
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| *v <= CONFIG_VERSION)
        .ok_or_else(|| {
            value(
                KEY,
                format!(
                    "{written} is not a version that this orewyn reads; \
                     the newest is {CONFIG_VERSION}"
                ),
            )
        })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests fail loudly")]

    use super::*;
    use crate::config::Config;

    #[test]
    fn a_file_without_a_version_is_older_and_a_current_one_is_not() {
        assert_eq!(read("").unwrap().1, Some(0));
        let current = format!("config-version = {CONFIG_VERSION}");
        assert_eq!(read(&current).unwrap().1, None);
    }

    #[test]
    fn a_newer_file_is_refused_by_its_version_before_its_keys() {
        let text = "config-version = 2\nkey-of-the-future = true";
        let error = Config::from_toml(text).unwrap_err().to_string();
        assert!(error.contains("`config-version`"), "{error}");
    }

    #[test]
    fn a_version_that_is_no_count_is_refused() {
        for text in ["config-version = -1", "config-version = \"1\""] {
            let error = Config::from_toml(text).unwrap_err().to_string();
            assert!(error.contains("`config-version`"), "{text}: {error}");
        }
    }
}
