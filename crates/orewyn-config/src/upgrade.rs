//! The version of the config schema, and the upgrade of an older file
//! ([ADR-0308](../../../docs/adr/ADR-0308-version-the-config-schema.md)).

use toml::{Table, Value};

use crate::config::settings::value;
use crate::config::{ConfigError, ConfigFile};

/// The schema that this build reads. Raise it when a key is renamed, removed or
/// changes its meaning or default, and add the step from the version before.
pub const CONFIG_VERSION: u32 = 3;

const KEY: &str = "config-version";

/// `STEPS[n]` turns a file of version `n` into one of version `n + 1`; the
/// array length makes a new version without its step a compile error.
const STEPS: [fn(&mut Table); CONFIG_VERSION as usize] = [
    unversioned,
    chunks_left_the_tick,
    chat_signing_replaced_a_flag,
];

/// Version 0 is a file without the version key. Every key added since was
/// optional, so nothing changes.
fn unversioned(_: &mut Table) {}

/// `worlds.job-share` was the share of a tick that made chunks. No tick makes them now
/// ([ADR-0550](../../../docs/adr/ADR-0550-chunks-are-made-beside-the-ticks.md)).
fn chunks_left_the_tick(file: &mut Table) {
    if let Some(Value::Table(worlds)) = file.get_mut("worlds") {
        worlds.remove("job-share");
    }
}

/// `enforce-secure-chat` became `chat-signing`
/// ([ADR-2622](../../../docs/adr/ADR-2622-signed-chat-is-relayed.md)). A value
/// that is no flag stays, so that it is refused.
fn chat_signing_replaced_a_flag(file: &mut Table) {
    const OLD: &str = "enforce-secure-chat";
    let Some(required) = file.get(OLD).and_then(Value::as_bool) else {
        return;
    };
    file.remove(OLD);
    let signing = if required { "require" } else { "relay" };
    file.entry("chat-signing").or_insert(signing.into());
}

/// The keys of a config file of any version up to this one, upgraded and as
/// written, and its version.
pub(super) fn upgraded(text: &str) -> Result<(Table, Table, u32), ConfigError> {
    let parse = |e: toml::de::Error| ConfigError::parse(&e, text);
    let mut table: Table = toml::from_str(text).map_err(parse)?;
    let version = version(table.get(KEY))?;
    let written = table.clone();
    for step in STEPS.iter().skip(version as usize) {
        step(&mut table);
    }
    Ok((table, written, version))
}

/// Parses the text of a config file of any version up to this one. Also returns
/// the version of the file when it is older.
pub(super) fn read(text: &str) -> Result<(ConfigFile, Option<u32>), ConfigError> {
    let parse = |e: toml::de::Error| ConfigError::parse(&e, text);
    let (table, written, version) = upgraded(text)?;
    // The text, when no step changed anything, so that errors name their line.
    let file = if table == written {
        toml::from_str(text).map_err(parse)?
    } else {
        table.try_into().map_err(parse)?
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
                    "{written} is not a version that this Orewyn reads; \
                     the newest is {CONFIG_VERSION}"
                ),
            )
        })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "tests fail loudly")]

    use super::*;
    use crate::config::{ChatSigning, Config};

    #[test]
    fn a_file_without_a_version_is_older_and_a_current_one_is_not() {
        assert_eq!(read("").unwrap().1, Some(0));
        let current = format!("config-version = {CONFIG_VERSION}");
        assert_eq!(read(&current).unwrap().1, None);
    }

    #[test]
    fn a_newer_file_is_refused_by_its_version_before_its_keys() {
        let text = "config-version = 1000\nkey-of-the-future = true";
        let error = Config::from_toml(text).unwrap_err().to_string();
        assert!(error.contains("`config-version`"), "{error}");
    }

    #[test]
    fn a_key_that_is_gone_is_left_out_of_an_older_file_and_refused_in_a_current_one() {
        let text = "[worlds]\njob-share = 50\nunload-delay = 7";
        let (file, from) = read(text).unwrap();
        assert_eq!((file.worlds.unload_delay, from), (7, Some(0)));
        let current = format!("config-version = {CONFIG_VERSION}\n{text}");
        assert!(read(&current).is_err());
    }

    #[test]
    fn the_old_secure_chat_flag_becomes_chat_signing() {
        for (old, signing) in [
            ("true", ChatSigning::Require),
            ("false", ChatSigning::Relay),
        ] {
            let text = format!("config-version = 2\nenforce-secure-chat = {old}");
            let (file, from) = read(&text).unwrap();
            assert_eq!((file.chat_signing, from), (signing, Some(2)));
        }
        let both = "enforce-secure-chat = false\nchat-signing = \"off\"";
        assert_eq!(read(both).unwrap().0.chat_signing, ChatSigning::Off);
        assert!(read("enforce-secure-chat = 1").is_err());
        let current = format!("config-version = {CONFIG_VERSION}\nenforce-secure-chat = false");
        assert!(read(&current).is_err());
    }

    #[test]
    fn a_version_that_is_no_count_is_refused() {
        for text in ["config-version = -1", "config-version = \"1\""] {
            let error = Config::from_toml(text).unwrap_err().to_string();
            assert!(error.contains("`config-version`"), "{text}: {error}");
        }
    }
}
